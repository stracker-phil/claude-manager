//! What a plan is about to replace, read just before it is applied: the content of every file it writes over,
//! removes or moves, checked against the content the plan was made from, and the folders it will make.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::entry::{ChangeKind, ContentHash, FileRecord};
use crate::edits::writer::{FileChange, Fingerprint};

/// A file's record with the bytes it held before the change, when the change replaces, removes or moves one.
pub struct Captured {
    pub record: FileRecord,
    pub before: Option<Vec<u8>>,
}

pub struct Snapshot {
    pub files: Vec<Captured>,
    pub made_folders: Vec<PathBuf>,
}

impl Snapshot {
    /// Reads what `changes` replace before any of them runs. Content that no longer matches what the plan was made
    /// from isn't kept (applying the plan then conflicts anyway).
    pub fn take(changes: &[&FileChange]) -> Self {
        let mut made_folders: Vec<PathBuf> = Vec::new();
        for change in changes {
            for folder in change.missing_folders() {
                if !made_folders.contains(&folder) {
                    made_folders.push(folder);
                }
            }
        }
        Self {
            files: changes.iter().flat_map(|change| captures(change)).collect(),
            made_folders,
        }
    }
}

/// A trashed folder is recorded as the removal of each file in it, so Revert restores them from the history even
/// after the Trash is emptied.
fn captures(change: &FileChange) -> Vec<Captured> {
    match change {
        FileChange::Trash { files, .. } => files
            .iter()
            .map(|(path, expected)| {
                capture(&FileChange::Delete {
                    path: path.clone(),
                    expected: expected.clone(),
                })
            })
            .collect(),
        other => vec![capture(other)],
    }
}

fn capture(change: &FileChange) -> Captured {
    let record = |kind, path: &Path| FileRecord {
        kind,
        path: path.to_path_buf(),
        from: None,
        before: None,
        after: None,
        mode: None,
    };
    match change {
        FileChange::Write {
            path,
            expected,
            content,
        } => {
            let before = read_matching(path, expected);
            Captured {
                record: FileRecord {
                    before: before.as_deref().map(ContentHash::of),
                    after: Some(ContentHash::of(content.as_bytes())),
                    ..record(ChangeKind::Write, path)
                },
                before,
            }
        }
        FileChange::Create { path, content } => Captured {
            record: FileRecord {
                after: Some(ContentHash::of(content.as_bytes())),
                ..record(ChangeKind::Create, path)
            },
            before: None,
        },
        FileChange::Delete { path, expected } => {
            let before = read_matching(path, expected);
            Captured {
                record: FileRecord {
                    before: before.as_deref().map(ContentHash::of),
                    mode: mode_of(path),
                    ..record(ChangeKind::Delete, path)
                },
                before,
            }
        }
        FileChange::Copy { from, to, expected } => copied(ChangeKind::Copy, from, to, expected),
        FileChange::Restore {
            from, to, expected, ..
        } => copied(ChangeKind::Restore, from, to, expected),
        FileChange::Rename { from, to, expected } => {
            let before = read_matching(from, expected);
            let hash = before.as_deref().map(ContentHash::of);
            Captured {
                record: FileRecord {
                    from: Some(from.clone()),
                    before: hash.clone(),
                    after: hash,
                    mode: mode_of(from),
                    ..record(ChangeKind::Rename, to)
                },
                before,
            }
        }
        FileChange::RemoveDir { path } | FileChange::Trash { path, .. } => Captured {
            record: record(ChangeKind::RemoveDir, path),
            before: None,
        },
    }
}

/// A file made from `from`'s bytes: no content before, the hash of what lands after.
fn copied(kind: ChangeKind, from: &Path, to: &Path, expected: &Fingerprint) -> Captured {
    Captured {
        record: FileRecord {
            kind,
            path: to.to_path_buf(),
            from: Some(from.to_path_buf()),
            before: None,
            after: read_matching(from, expected)
                .as_deref()
                .map(ContentHash::of),
            mode: None,
        },
        before: None,
    }
}

fn mode_of(path: &Path) -> Option<u32> {
    fs::metadata(path)
        .ok()
        .map(|meta| meta.permissions().mode() & 0o7777)
}

/// The file's bytes when they are still the content the plan was made from.
fn read_matching(path: &Path, expected: &Fingerprint) -> Option<Vec<u8>> {
    let bytes = fs::read(path).ok()?;
    (Fingerprint::of(&bytes) == *expected).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    fn put(path: &Path, content: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn fingerprint(content: &str) -> Fingerprint {
        Fingerprint::of(content.as_bytes())
    }

    fn take(change: &FileChange) -> Snapshot {
        Snapshot::take(&[change])
    }

    #[test]
    fn a_write_keeps_the_bytes_it_replaces_and_both_hashes() {
        let root = temp_config_dir();
        let path = root.path().join("notes.md");
        put(&path, b"old\n");
        let snapshot = take(&FileChange::Write {
            path: path.clone(),
            expected: fingerprint("old\n"),
            content: "new\n".into(),
        });
        assert_eq!(snapshot.files.len(), 1);
        let captured = &snapshot.files[0];
        assert_eq!(
            captured.record,
            FileRecord {
                kind: ChangeKind::Write,
                path,
                from: None,
                before: Some(ContentHash::of(b"old\n")),
                after: Some(ContentHash::of(b"new\n")),
                mode: None,
            }
        );
        assert_eq!(captured.before.as_deref(), Some(&b"old\n"[..]));
        assert!(snapshot.made_folders.is_empty());
    }

    #[test]
    fn content_that_no_longer_matches_the_plan_is_not_kept() {
        let root = temp_config_dir();
        let path = root.path().join("notes.md");
        put(&path, b"edited elsewhere\n");
        let snapshot = take(&FileChange::Write {
            path: path.clone(),
            expected: fingerprint("planned\n"),
            content: "new\n".into(),
        });
        let captured = &snapshot.files[0];
        assert_eq!(captured.record.before, None);
        assert_eq!(captured.record.after, Some(ContentHash::of(b"new\n")));
        assert_eq!(captured.before, None);
    }

    #[test]
    fn a_create_keeps_no_content_before_only_the_hash_after() {
        let root = temp_config_dir();
        let path = root.path().join("rules/style.md");
        let snapshot = take(&FileChange::Create {
            path: path.clone(),
            content: "Be brief.\n".into(),
        });
        let captured = &snapshot.files[0];
        assert_eq!(
            captured.record,
            FileRecord {
                kind: ChangeKind::Create,
                path,
                from: None,
                before: None,
                after: Some(ContentHash::of(b"Be brief.\n")),
                mode: None,
            }
        );
        assert_eq!(captured.before, None);
    }

    #[test]
    fn a_delete_keeps_the_bytes_and_the_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_config_dir();
        let path = root.path().join("old.md");
        put(&path, b"bye\n");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let snapshot = take(&FileChange::Delete {
            path: path.clone(),
            expected: fingerprint("bye\n"),
        });
        let captured = &snapshot.files[0];
        assert_eq!(
            captured.record,
            FileRecord {
                kind: ChangeKind::Delete,
                path,
                from: None,
                before: Some(ContentHash::of(b"bye\n")),
                after: None,
                mode: Some(0o640),
            }
        );
        assert_eq!(captured.before.as_deref(), Some(&b"bye\n"[..]));
    }

    #[test]
    fn a_delete_of_a_missing_file_keeps_nothing() {
        let root = temp_config_dir();
        let path = root.path().join("gone.md");
        let snapshot = take(&FileChange::Delete {
            path: path.clone(),
            expected: fingerprint("bye\n"),
        });
        assert_eq!(
            snapshot.files[0].record,
            FileRecord {
                kind: ChangeKind::Delete,
                path,
                from: None,
                before: None,
                after: None,
                mode: None,
            }
        );
        assert_eq!(snapshot.files[0].before, None);
    }

    #[test]
    fn a_copy_keeps_its_source_and_the_hash_after_but_no_content() {
        let root = temp_config_dir();
        let from = root.path().join("a.md");
        let to = root.path().join("b.md");
        put(&from, b"same\n");
        let snapshot = take(&FileChange::Copy {
            from: from.clone(),
            to: to.clone(),
            expected: fingerprint("same\n"),
        });
        let captured = &snapshot.files[0];
        assert_eq!(
            captured.record,
            FileRecord {
                kind: ChangeKind::Copy,
                path: to,
                from: Some(from),
                before: None,
                after: Some(ContentHash::of(b"same\n")),
                mode: None,
            }
        );
        assert_eq!(captured.before, None);
    }

    #[test]
    fn a_restore_is_recorded_like_a_copy_of_the_kept_content() {
        let root = temp_config_dir();
        let from = root.path().join("history/0.before");
        let to = root.path().join("back.md");
        put(&from, b"kept\n");
        let snapshot = take(&FileChange::Restore {
            from: from.clone(),
            to: to.clone(),
            expected: fingerprint("kept\n"),
            mode: 0o600,
        });
        assert_eq!(
            snapshot.files[0].record,
            FileRecord {
                kind: ChangeKind::Restore,
                path: to,
                from: Some(from),
                before: None,
                after: Some(ContentHash::of(b"kept\n")),
                mode: None,
            }
        );
        assert_eq!(snapshot.files[0].before, None);
    }

    #[test]
    fn a_rename_keeps_the_bytes_the_hash_both_ways_and_the_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_config_dir();
        let from = root.path().join("a.md");
        let to = root.path().join("b.md");
        put(&from, b"moving\n");
        fs::set_permissions(&from, fs::Permissions::from_mode(0o600)).unwrap();
        let snapshot = take(&FileChange::Rename {
            from: from.clone(),
            to: to.clone(),
            expected: fingerprint("moving\n"),
        });
        let captured = &snapshot.files[0];
        let hash = ContentHash::of(b"moving\n");
        assert_eq!(
            captured.record,
            FileRecord {
                kind: ChangeKind::Rename,
                path: to,
                from: Some(from),
                before: Some(hash.clone()),
                after: Some(hash),
                mode: Some(0o600),
            }
        );
        assert_eq!(captured.before.as_deref(), Some(&b"moving\n"[..]));
    }

    #[test]
    fn removing_a_folder_is_recorded_as_the_folder_alone() {
        let root = temp_config_dir();
        let path = root.path().join("empty");
        fs::create_dir(&path).unwrap();
        let snapshot = take(&FileChange::RemoveDir { path: path.clone() });
        assert_eq!(
            snapshot.files[0].record,
            FileRecord {
                kind: ChangeKind::RemoveDir,
                path,
                from: None,
                before: None,
                after: None,
                mode: None,
            }
        );
        assert_eq!(snapshot.files[0].before, None);
    }

    #[test]
    fn a_trashed_folder_is_recorded_as_one_removal_per_file_with_bytes_and_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_config_dir();
        let folder = root.path().join("skills/release-notes");
        let skill = folder.join("SKILL.md");
        let script = folder.join("scripts/collect.sh");
        put(&skill, b"Write release notes.\n");
        put(&script, b"echo notes\n");
        fs::set_permissions(&skill, fs::Permissions::from_mode(0o644)).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let snapshot = take(&FileChange::Trash {
            path: folder,
            files: vec![
                (skill.clone(), fingerprint("Write release notes.\n")),
                (script.clone(), fingerprint("echo notes\n")),
            ],
        });
        let records: Vec<&FileRecord> = snapshot.files.iter().map(|c| &c.record).collect();
        assert_eq!(
            records,
            vec![
                &FileRecord {
                    kind: ChangeKind::Delete,
                    path: skill,
                    from: None,
                    before: Some(ContentHash::of(b"Write release notes.\n")),
                    after: None,
                    mode: Some(0o644),
                },
                &FileRecord {
                    kind: ChangeKind::Delete,
                    path: script,
                    from: None,
                    before: Some(ContentHash::of(b"echo notes\n")),
                    after: None,
                    mode: Some(0o755),
                },
            ]
        );
        assert_eq!(
            snapshot.files[0].before.as_deref(),
            Some(&b"Write release notes.\n"[..])
        );
        assert_eq!(
            snapshot.files[1].before.as_deref(),
            Some(&b"echo notes\n"[..])
        );
        assert!(snapshot.made_folders.is_empty());
    }

    #[test]
    fn only_folders_that_do_not_exist_yet_are_listed_as_made() {
        let root = temp_config_dir();
        let existing = root.path().join("skills");
        fs::create_dir(&existing).unwrap();
        let snapshot = take(&FileChange::Create {
            path: existing.join("review/deep/SKILL.md"),
            content: String::new(),
        });
        assert_eq!(
            snapshot.made_folders,
            vec![existing.join("review/deep"), existing.join("review")]
        );
    }

    #[test]
    fn a_file_in_an_existing_folder_makes_no_folder() {
        let root = temp_config_dir();
        let snapshot = take(&FileChange::Create {
            path: root.path().join("a.md"),
            content: String::new(),
        });
        assert!(snapshot.made_folders.is_empty());
    }

    #[test]
    fn copies_renames_and_restores_list_the_folders_of_their_target() {
        let root = temp_config_dir();
        let from = root.path().join("a.md");
        put(&from, b"x");
        let expected = fingerprint("x");
        let changes = [
            FileChange::Copy {
                from: from.clone(),
                to: root.path().join("one/b.md"),
                expected: expected.clone(),
            },
            FileChange::Rename {
                from: from.clone(),
                to: root.path().join("two/b.md"),
                expected: expected.clone(),
            },
            FileChange::Restore {
                from,
                to: root.path().join("three/b.md"),
                expected,
                mode: 0o644,
            },
        ];
        let snapshot = Snapshot::take(&changes.iter().collect::<Vec<_>>());
        assert_eq!(
            snapshot.made_folders,
            vec![
                root.path().join("one"),
                root.path().join("two"),
                root.path().join("three")
            ]
        );
    }

    #[test]
    fn a_folder_two_changes_make_is_listed_once() {
        let root = temp_config_dir();
        let changes = [
            FileChange::Create {
                path: root.path().join("new/a.md"),
                content: String::new(),
            },
            FileChange::Create {
                path: root.path().join("new/b.md"),
                content: String::new(),
            },
        ];
        let snapshot = Snapshot::take(&changes.iter().collect::<Vec<_>>());
        assert_eq!(snapshot.made_folders, vec![root.path().join("new")]);
        assert_eq!(snapshot.files.len(), 2);
    }

    #[test]
    fn files_are_recorded_in_the_order_of_the_changes() {
        let root = temp_config_dir();
        let a = root.path().join("a.md");
        let b = root.path().join("b.md");
        let changes = [
            FileChange::Create {
                path: b.clone(),
                content: String::new(),
            },
            FileChange::Create {
                path: a.clone(),
                content: String::new(),
            },
        ];
        let snapshot = Snapshot::take(&changes.iter().collect::<Vec<_>>());
        let paths: Vec<&PathBuf> = snapshot.files.iter().map(|f| &f.record.path).collect();
        assert_eq!(paths, vec![&b, &a]);
    }
}
