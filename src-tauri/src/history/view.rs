//! The history as the page shows it: a file's entries, newest first, with the time formatted in Rust (ADR 0010),
//! and what an entry's file held before compared with what it holds now (Show Changes).

use std::path::Path;

use chrono::{DateTime, Local};
use serde::Serialize;
use ts_rs::TS;

use super::entry::{ChangeKind, Entry, FileRecord};
use super::revert::{read, text};
use super::store::{History, MAX_AGE, MAX_ENTRIES};
use crate::edits::plan::diff::{FileDiff, file_diff};
use crate::edits::plan::noted;
use crate::environment::profiles::tildify;
use crate::error::{AppError, AppResult};
use crate::time_format;

/// One applied change of a file.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    /// When it was applied, in UTC milliseconds.
    #[ts(type = "number")]
    pub time: i64,
    /// `Nov 17, 2026, 14:05`, as the Mac's region writes it (`time_format::date_time`).
    pub when: String,
    /// The plan's summary: `Save Release notes`.
    pub summary: String,
    /// What it did to this file: `Saved`, `Created`, `Moved here from ~/…`.
    pub change: String,
    /// Other files the same change touched.
    pub others: u32,
}

/// What the history keeps, for Settings → Privacy & Data.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct HistoryInfo {
    pub entries: u32,
    /// `12 changes kept · the last 200, for 30 days`.
    pub text: String,
}

/// The entries that touched `path`, newest first.
pub fn file_history(history: &History, path: &Path, home: &Path) -> Vec<HistoryEntry> {
    history
        .entries()
        .into_iter()
        .filter_map(|entry| {
            let (_, record) = entry.record_for(path)?;
            Some(HistoryEntry {
                change: change_text(record, path, home),
                others: entry.files.len().saturating_sub(1) as u32,
                when: format_time(entry.time),
                id: entry.id.clone(),
                time: entry.time,
                summary: entry.summary.clone(),
            })
        })
        .collect()
}

pub fn info(history: &History) -> HistoryInfo {
    let entries = history.entries().len();
    let kept = match entries {
        0 => "No changes kept".to_string(),
        1 => "1 change kept".to_string(),
        n => format!("{n} changes kept"),
    };
    HistoryInfo {
        entries: entries as u32,
        text: format!(
            "{kept} · the last {MAX_ENTRIES}, for {} days",
            MAX_AGE.as_secs() / (24 * 60 * 60)
        ),
    }
}

/// What `path` held before the entry `id` compared with what it holds now.
pub fn changes(history: &History, id: &str, path: &Path, home: &Path) -> AppResult<FileDiff> {
    let entry = history.entry(id)?;
    let (index, _) = entry
        .record_for(path)
        .ok_or_else(|| AppError::NotFound("This change didn't touch that file".into()))?;
    let now = read(path)?;
    let note = match &now {
        Some(_) => format!("Before “{}” → now", entry.summary),
        None => format!("Before “{}” → now removed", entry.summary),
    };
    let now = now.map(|bytes| text(&bytes)).unwrap_or_default();
    let before = before_text(history, &entry, index, path, &now)?;
    Ok(noted(
        file_diff(path, tildify(home, path), &before, &now),
        note,
    ))
}

/// What `path` held before the change: nothing for a file it made or moved here; a copy's source stayed as it is.
fn before_text(
    history: &History,
    entry: &Entry,
    index: usize,
    path: &Path,
    now: &str,
) -> AppResult<String> {
    let at_target = entry.files[index].path == path;
    match entry.files[index].kind {
        ChangeKind::Create | ChangeKind::Restore | ChangeKind::RemoveDir => Ok(String::new()),
        ChangeKind::Copy | ChangeKind::Rename if at_target => Ok(String::new()),
        ChangeKind::Copy => Ok(now.to_string()),
        ChangeKind::Write | ChangeKind::Delete | ChangeKind::Rename => {
            Ok(text(&history.before(entry, index)?))
        }
    }
}

fn change_text(record: &FileRecord, path: &Path, home: &Path) -> String {
    let from = record.from.as_deref().map(|from| tildify(home, from));
    let to = tildify(home, &record.path);
    let source = record.from.as_deref() == Some(path);
    match record.kind {
        ChangeKind::Write => "Saved".into(),
        ChangeKind::Create => "Created".into(),
        ChangeKind::Restore => "Restored".into(),
        ChangeKind::Delete => "Removed".into(),
        ChangeKind::RemoveDir => "Folder removed".into(),
        ChangeKind::Copy if source => format!("Copied to {to}"),
        ChangeKind::Copy => format!("Copied here from {}", from.unwrap_or_default()),
        ChangeKind::Rename if source => format!("Moved to {to}"),
        ChangeKind::Rename => format!("Moved here from {}", from.unwrap_or_default()),
    }
}

/// `Nov 17, 2026, 14:05` as the Mac's region writes it, in its time zone.
pub fn format_time(millis: i64) -> String {
    DateTime::from_timestamp_millis(millis)
        .map(|time| time_format::date_time(time.with_timezone(&Local)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::writer::{FileChange, Fingerprint};
    use crate::history::Snapshot;
    use crate::test_support::temp_config_dir;
    use chrono::{NaiveDateTime, TimeZone, Utc};
    use serde_json::json;
    use std::fs;
    use std::path::PathBuf;

    const BASE: i64 = 1_731_852_300_000;

    struct World {
        root: tempfile::TempDir,
        history: History,
    }

    impl World {
        fn new() -> Self {
            let root = temp_config_dir();
            let history = History::open(&root.path().join("config"));
            Self { root, history }
        }

        fn home(&self) -> &Path {
            self.root.path()
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.path().join(name)
        }

        fn put(&self, name: &str, content: &str) -> PathBuf {
            let path = self.path(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        }

        /// Reads what the change replaces, runs `apply` (the change on disk), records the entry.
        fn record(
            &self,
            summary: &str,
            at: i64,
            changes: &[FileChange],
            apply: impl FnOnce(),
        ) -> Entry {
            let refs: Vec<&FileChange> = changes.iter().collect();
            let snapshot = Snapshot::take(&refs);
            apply();
            self.history
                .record(
                    snapshot,
                    summary,
                    Path::new("/demo/.claude"),
                    None,
                    DateTime::from_timestamp_millis(at).unwrap(),
                )
                .unwrap()
        }

        fn save(&self, name: &str, before: &str, after: &str, summary: &str, at: i64) -> Entry {
            let path = self.put(name, before);
            self.record(
                summary,
                at,
                &[FileChange::Write {
                    path: path.clone(),
                    expected: Fingerprint::of(before.as_bytes()),
                    content: after.into(),
                }],
                || fs::write(&path, after).unwrap(),
            )
        }

        fn create(&self, name: &str, content: &str, summary: &str, at: i64) -> Entry {
            let path = self.path(name);
            self.record(
                summary,
                at,
                &[FileChange::Create {
                    path: path.clone(),
                    content: content.into(),
                }],
                || fs::write(&path, content).unwrap(),
            )
        }

        fn history_of(&self, name: &str) -> Vec<HistoryEntry> {
            file_history(&self.history, &self.path(name), self.home())
        }

        fn changes(&self, entry: &Entry, name: &str) -> AppResult<FileDiff> {
            changes(&self.history, &entry.id, &self.path(name), self.home())
        }
    }

    fn change_of(world: &World, name: &str) -> String {
        world.history_of(name).remove(0).change
    }

    #[test]
    fn a_files_history_lists_its_entries_newest_first() {
        let world = World::new();
        let first = world.save("a.md", "1\n", "2\n", "Save first", BASE);
        world.save("b.md", "x\n", "y\n", "Save other file", BASE + 1000);
        let third = world.save("a.md", "2\n", "3\n", "Save third", BASE + 2000);

        let listed = world.history_of("a.md");
        assert_eq!(
            listed,
            vec![
                HistoryEntry {
                    id: third.id,
                    time: BASE + 2000,
                    when: format_time(BASE + 2000),
                    summary: "Save third".into(),
                    change: "Saved".into(),
                    others: 0,
                },
                HistoryEntry {
                    id: first.id,
                    time: BASE,
                    when: format_time(BASE),
                    summary: "Save first".into(),
                    change: "Saved".into(),
                    others: 0,
                },
            ]
        );
    }

    #[test]
    fn a_file_nothing_touched_has_no_history() {
        let world = World::new();
        world.save("a.md", "1\n", "2\n", "Save a", BASE);
        assert_eq!(world.history_of("other.md"), Vec::new());
    }

    #[test]
    fn an_entry_counts_the_other_files_it_touched() {
        let world = World::new();
        let one = world.put("one.md", "1\n");
        let two = world.put("two.md", "2\n");
        let three = world.path("three.md");
        world.record(
            "Update three files",
            BASE,
            &[
                FileChange::Write {
                    path: one.clone(),
                    expected: Fingerprint::of(b"1\n"),
                    content: "11\n".into(),
                },
                FileChange::Write {
                    path: two,
                    expected: Fingerprint::of(b"2\n"),
                    content: "22\n".into(),
                },
                FileChange::Create {
                    path: three,
                    content: "3\n".into(),
                },
            ],
            || {},
        );
        assert_eq!(world.history_of("one.md")[0].others, 2);
        assert_eq!(world.history_of("three.md")[0].others, 2);
    }

    #[test]
    fn each_kind_of_change_reads_as_a_short_phrase() {
        let world = World::new();
        world.save("written.md", "1\n", "2\n", "Save", BASE);
        world.create("created.md", "x\n", "Create", BASE + 1);
        let doomed = world.put("doomed.md", "bye\n");
        world.record(
            "Delete",
            BASE + 2,
            &[FileChange::Delete {
                path: doomed.clone(),
                expected: Fingerprint::of(b"bye\n"),
            }],
            || fs::remove_file(&doomed).unwrap(),
        );
        let folder = world.path("folder");
        fs::create_dir(&folder).unwrap();
        world.record(
            "Remove folder",
            BASE + 3,
            &[FileChange::RemoveDir {
                path: folder.clone(),
            }],
            || fs::remove_dir(&folder).unwrap(),
        );
        let kept = world.put("kept.md", "kept\n");
        let back = world.path("back.md");
        world.record(
            "Restore",
            BASE + 4,
            &[FileChange::Restore {
                from: kept,
                to: back.clone(),
                expected: Fingerprint::of(b"kept\n"),
                mode: 0o644,
            }],
            || fs::write(&back, "kept\n").unwrap(),
        );

        for (name, expected) in [
            ("written.md", "Saved"),
            ("created.md", "Created"),
            ("doomed.md", "Removed"),
            ("folder", "Folder removed"),
            ("back.md", "Restored"),
        ] {
            assert_eq!(change_of(&world, name), expected, "{name}");
        }
    }

    #[test]
    fn a_move_reads_differently_from_each_end() {
        let world = World::new();
        let from = world.put("old.md", "moving\n");
        let to = world.path("new.md");
        world.record(
            "Move old",
            BASE,
            &[FileChange::Rename {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(b"moving\n"),
            }],
            || fs::rename(&from, &to).unwrap(),
        );
        assert_eq!(change_of(&world, "old.md"), "Moved to ~/new.md");
        assert_eq!(change_of(&world, "new.md"), "Moved here from ~/old.md");
    }

    #[test]
    fn a_copy_reads_differently_from_each_end() {
        let world = World::new();
        let from = world.put("a.md", "same\n");
        let to = world.path("b.md");
        world.record(
            "Duplicate a",
            BASE,
            &[FileChange::Copy {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(b"same\n"),
            }],
            || fs::copy(&from, &to).map(|_| ()).unwrap(),
        );
        assert_eq!(change_of(&world, "a.md"), "Copied to ~/b.md");
        assert_eq!(change_of(&world, "b.md"), "Copied here from ~/a.md");
    }

    #[test]
    fn a_path_outside_home_is_shown_in_full() {
        let world = World::new();
        let home = world.path("home");
        let from = world.put("elsewhere/a.md", "x\n");
        let to = home.join("b.md");
        fs::create_dir(&home).unwrap();
        world.record(
            "Move a",
            BASE,
            &[FileChange::Rename {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(b"x\n"),
            }],
            || fs::rename(&from, &to).unwrap(),
        );
        let listed = file_history(&world.history, &to, &home);
        assert_eq!(
            listed[0].change,
            format!("Moved here from {}", from.display())
        );
    }

    #[test]
    fn the_time_is_shown_in_the_local_zone_to_the_minute() {
        let at = Utc.with_ymd_and_hms(2026, 11, 17, 14, 5, 0).unwrap();
        let shown = format_time(at.timestamp_millis());
        let parsed = NaiveDateTime::parse_from_str(&shown, "%b %-d, %Y, %H:%M").unwrap();
        assert_eq!(
            Local.from_local_datetime(&parsed).earliest().unwrap(),
            at.with_timezone(&Local)
        );
    }

    #[test]
    fn a_time_out_of_range_shows_as_nothing() {
        assert_eq!(format_time(i64::MAX), "");
    }

    #[test]
    fn a_history_entry_reaches_the_page_in_camel_case() {
        let entry = HistoryEntry {
            id: "1731852300000-0a1b2c3d".into(),
            time: BASE,
            when: "Nov 17, 2026, 14:05".into(),
            summary: "Save a".into(),
            change: "Saved".into(),
            others: 1,
        };
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "id": "1731852300000-0a1b2c3d",
                "time": BASE,
                "when": "Nov 17, 2026, 14:05",
                "summary": "Save a",
                "change": "Saved",
                "others": 1,
            })
        );
        assert_eq!(
            serde_json::to_value(HistoryInfo {
                entries: 2,
                text: "2 changes kept · the last 200, for 30 days".into()
            })
            .unwrap(),
            json!({ "entries": 2, "text": "2 changes kept · the last 200, for 30 days" })
        );
    }

    #[test]
    fn the_info_counts_the_changes_kept() {
        let world = World::new();
        assert_eq!(
            info(&world.history),
            HistoryInfo {
                entries: 0,
                text: "No changes kept · the last 200, for 30 days".into()
            }
        );
        world.save("a.md", "1\n", "2\n", "Save a", BASE);
        assert_eq!(
            info(&world.history),
            HistoryInfo {
                entries: 1,
                text: "1 change kept · the last 200, for 30 days".into()
            }
        );
        world.save("a.md", "2\n", "3\n", "Save a again", BASE + 1000);
        assert_eq!(
            info(&world.history),
            HistoryInfo {
                entries: 2,
                text: "2 changes kept · the last 200, for 30 days".into()
            }
        );
    }

    #[test]
    fn changes_of_a_save_compare_what_it_replaced_with_what_the_file_holds_now() {
        let world = World::new();
        let entry = world.save("notes.md", "old\n", "new\n", "Save Notes", BASE);
        let diff = world.changes(&entry, "notes.md").unwrap();
        assert_eq!(diff.path, world.path("notes.md"));
        assert_eq!(diff.display_path, "~/notes.md");
        assert_eq!((diff.added, diff.removed), (1, 1));
        assert_eq!(diff.note.as_deref(), Some("Before “Save Notes” → now"));
    }

    #[test]
    fn changes_of_a_file_edited_since_show_the_difference_to_its_current_content() {
        let world = World::new();
        let entry = world.save("notes.md", "a\nb\n", "a\nc\n", "Save Notes", BASE);
        fs::write(world.path("notes.md"), "a\nb\nd\n").unwrap();
        let diff = world.changes(&entry, "notes.md").unwrap();
        assert_eq!((diff.added, diff.removed), (1, 0));
    }

    #[test]
    fn changes_of_a_created_file_start_from_nothing() {
        let world = World::new();
        let entry = world.create("new.md", "one\ntwo\n", "Create new", BASE);
        let diff = world.changes(&entry, "new.md").unwrap();
        assert_eq!((diff.added, diff.removed), (2, 0));
        assert_eq!(diff.note.as_deref(), Some("Before “Create new” → now"));
    }

    #[test]
    fn changes_of_a_removed_file_show_its_content_going_and_say_it_is_removed() {
        let world = World::new();
        let path = world.put("gone.md", "bye\nnow\n");
        let entry = world.record(
            "Delete gone",
            BASE,
            &[FileChange::Delete {
                path: path.clone(),
                expected: Fingerprint::of(b"bye\nnow\n"),
            }],
            || fs::remove_file(&path).unwrap(),
        );
        let diff = world.changes(&entry, "gone.md").unwrap();
        assert_eq!((diff.added, diff.removed), (0, 2));
        assert_eq!(
            diff.note.as_deref(),
            Some("Before “Delete gone” → now removed")
        );
    }

    #[test]
    fn changes_of_a_move_show_the_content_leaving_the_old_path_and_arriving_at_the_new_one() {
        let world = World::new();
        let from = world.put("old.md", "one\ntwo\n");
        let to = world.path("new.md");
        let entry = world.record(
            "Move old",
            BASE,
            &[FileChange::Rename {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(b"one\ntwo\n"),
            }],
            || fs::rename(&from, &to).unwrap(),
        );
        let at_old = world.changes(&entry, "old.md").unwrap();
        assert_eq!((at_old.added, at_old.removed), (0, 2));
        assert_eq!(
            at_old.note.as_deref(),
            Some("Before “Move old” → now removed")
        );
        let at_new = world.changes(&entry, "new.md").unwrap();
        assert_eq!((at_new.added, at_new.removed), (2, 0));
        assert_eq!(at_new.note.as_deref(), Some("Before “Move old” → now"));
    }

    #[test]
    fn changes_of_a_copy_show_the_new_file_and_leave_the_source_unchanged() {
        let world = World::new();
        let from = world.put("a.md", "one\ntwo\n");
        let to = world.path("b.md");
        let entry = world.record(
            "Duplicate a",
            BASE,
            &[FileChange::Copy {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(b"one\ntwo\n"),
            }],
            || fs::copy(&from, &to).map(|_| ()).unwrap(),
        );
        let at_copy = world.changes(&entry, "b.md").unwrap();
        assert_eq!((at_copy.added, at_copy.removed), (2, 0));
        let at_source = world.changes(&entry, "a.md").unwrap();
        assert_eq!((at_source.added, at_source.removed), (0, 0));
    }

    #[test]
    fn changes_of_an_entry_that_is_gone_are_not_found() {
        let world = World::new();
        let result = changes(
            &world.history,
            "1731852300000-0a1b2c3d",
            &world.path("a.md"),
            world.home(),
        );
        assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
    }

    #[test]
    fn changes_of_a_file_the_entry_did_not_touch_are_not_found() {
        let world = World::new();
        let entry = world.save("a.md", "1\n", "2\n", "Save a", BASE);
        let result = world.changes(&entry, "other.md");
        assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
    }

    #[test]
    fn changes_of_a_save_whose_old_content_was_not_kept_are_not_found() {
        let world = World::new();
        let path = world.put("a.md", "edited elsewhere\n");
        let entry = world.record(
            "Save a",
            BASE,
            &[FileChange::Write {
                path: path.clone(),
                expected: Fingerprint::of(b"planned\n"),
                content: "new\n".into(),
            }],
            || fs::write(&path, "new\n").unwrap(),
        );
        let result = world.changes(&entry, "a.md");
        assert!(matches!(result, Err(AppError::NotFound(_))), "{result:?}");
    }
}
