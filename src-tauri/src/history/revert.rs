//! Revert: the plan that undoes an entry, file by file in reverse order: content written over comes back, files
//! made are removed, files removed come back, files moved go back, and the folders made for new files are removed
//! once empty. Each file must still hold what the entry left there; a file changed since refuses the revert
//! (`conflict`), so nothing newer is lost. A file already back as it was is left out.

use std::fs;
use std::io;
use std::path::Path;

use super::entry::{ChangeKind, ContentHash, Entry, FileRecord};
use super::store::History;
use crate::edits::plan::diff::file_diff;
use crate::edits::plan::{Plan, PlannedFile, noted};
use crate::edits::writer::{FileChange, Fingerprint};
use crate::environment::profiles::tildify;
use crate::error::{AppError, AppResult};

/// The permissions a restored file gets when the entry didn't note its own.
const DEFAULT_MODE: u32 = 0o644;

/// The plan that reverts the entry `id`; `home` shortens the paths the review shows.
pub fn plan(history: &History, id: &str, home: &Path) -> AppResult<Plan> {
    let entry = history.entry(id)?;
    let context = Context {
        history,
        entry: &entry,
        home,
    };
    let mut files: Vec<PlannedFile> = Vec::new();
    for (index, record) in entry.files.iter().enumerate().rev() {
        if let Some(file) = context.undo(index, record)? {
            files.push(file);
        }
    }
    if !files.is_empty() {
        let mut folders = entry.made_folders.clone();
        folders.sort_by_key(|folder| std::cmp::Reverse(folder.components().count()));
        files.extend(
            folders
                .iter()
                .filter(|folder| folder.is_dir())
                .map(|folder| PlannedFile::remove_dir(folder)),
        );
    }
    Ok(Plan {
        summary: format!("Revert “{}”", entry.summary),
        files,
        cost: None,
    })
}

struct Context<'a> {
    history: &'a History,
    entry: &'a Entry,
    home: &'a Path,
}

impl Context<'_> {
    fn shown(&self, path: &Path) -> String {
        tildify(self.home, path)
    }

    /// The file's change that undoes `record`; `None` when the file is already as it was before.
    fn undo(&self, index: usize, record: &FileRecord) -> AppResult<Option<PlannedFile>> {
        // A folder the change removed comes back with the files put back into it.
        if record.kind == ChangeKind::RemoveDir {
            return Ok(None);
        }
        let current = read(&record.path)?;
        let current_hash = current.as_deref().map(ContentHash::of);
        match record.kind {
            ChangeKind::Write => {
                if current_hash.is_some() && current_hash == record.before {
                    return Ok(None);
                }
                let current = self.unchanged(record, current)?;
                let before = self.before_text(index)?;
                Ok(Some(PlannedFile::write(
                    &record.path,
                    self.shown(&record.path),
                    &text(&current),
                    &before,
                )))
            }
            ChangeKind::Create | ChangeKind::Copy | ChangeKind::Restore => match current {
                None => Ok(None),
                Some(_) => {
                    let current = self.unchanged(record, current)?;
                    Ok(Some(self.remove(&record.path, &current)))
                }
            },
            ChangeKind::Delete => match current_hash {
                Some(hash) if Some(&hash) == record.before.as_ref() => Ok(None),
                Some(_) => Err(self.changed_since(&record.path)),
                None => self.restore(index, record).map(Some),
            },
            ChangeKind::Rename => self.move_back(record, current),
            ChangeKind::RemoveDir => Ok(None),
        }
    }

    /// The file's bytes when it still holds what the entry left there; `conflict` otherwise.
    fn unchanged(&self, record: &FileRecord, current: Option<Vec<u8>>) -> AppResult<Vec<u8>> {
        match current {
            Some(bytes) if Some(ContentHash::of(&bytes)) == record.after => Ok(bytes),
            _ => Err(self.changed_since(&record.path)),
        }
    }

    fn changed_since(&self, path: &Path) -> AppError {
        AppError::Conflict(format!(
            "{} changed since “{}”; reverting would lose that change",
            self.shown(path),
            self.entry.summary
        ))
    }

    fn before_text(&self, index: usize) -> AppResult<String> {
        String::from_utf8(self.history.before(self.entry, index)?)
            .map_err(|_| AppError::Invalid("Its content before this change isn't text".into()))
    }

    /// Removes `path`, which holds `current`; the review shows its text going away.
    fn remove(&self, path: &Path, current: &[u8]) -> PlannedFile {
        PlannedFile {
            change: FileChange::Delete {
                path: path.to_path_buf(),
                expected: Fingerprint::of(current),
            },
            diff: noted(
                file_diff(path, self.shown(path), &text(current), ""),
                "Removed again".into(),
            ),
            shown: true,
        }
    }

    /// Puts the removed file back from the kept content, with the permissions it had.
    fn restore(&self, index: usize, record: &FileRecord) -> AppResult<PlannedFile> {
        let bytes = self.history.before(self.entry, index)?;
        let path = &record.path;
        let from = self.history.before_path(self.entry, index);
        let diff = match std::str::from_utf8(&bytes) {
            Ok(content) => noted(
                file_diff(path, self.shown(path), "", content),
                "Restored".into(),
            ),
            Err(_) => {
                PlannedFile::copy(&from, path, self.shown(path), &bytes, "Restored".into()).diff
            }
        };
        Ok(PlannedFile {
            change: FileChange::Restore {
                from,
                to: path.clone(),
                expected: Fingerprint::of(&bytes),
                mode: record.mode.unwrap_or(DEFAULT_MODE),
            },
            diff,
            shown: true,
        })
    }

    /// Moves the renamed file back, when it still holds what was moved and its old place is free.
    fn move_back(
        &self,
        record: &FileRecord,
        current: Option<Vec<u8>>,
    ) -> AppResult<Option<PlannedFile>> {
        let Some(from) = &record.from else {
            return Ok(None);
        };
        let old = read(from)?;
        if current.is_none() && old.as_deref().map(ContentHash::of) == record.before {
            return Ok(None);
        }
        let current = self.unchanged(record, current)?;
        if old.is_some() {
            return Err(AppError::Conflict(format!(
                "{} exists again; reverting would replace it",
                self.shown(from)
            )));
        }
        let shown = text(&current);
        Ok(Some(PlannedFile {
            change: FileChange::Rename {
                from: record.path.clone(),
                to: from.clone(),
                expected: Fingerprint::of(&current),
            },
            diff: noted(
                file_diff(from, self.shown(from), &shown, &shown),
                format!("Moved back from {}", self.shown(&record.path)),
            ),
            shown: true,
        }))
    }
}

/// The file's bytes; `None` when there is none.
pub(super) fn read(path: &Path) -> AppResult<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AppError::Io(format!("{}: {e}", path.display()))),
    }
}

/// Bytes as the review shows them; not text shows as nothing.
pub(super) fn text(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use std::cmp::Reverse;
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;
    use crate::edits::writer::{FileWriter, TrashBin, WritePolicy};
    use crate::error::ErrorKind;
    use crate::history::snapshot::Snapshot;
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::temp_config_dir;

    const AGENT: &str = "agents/code-reviewer.md";
    const SCRIPT: &str = "skills/release-notes/scripts/collect.sh";
    const BINARY: [u8; 5] = [0, 159, 146, 150, 255];

    /// Every file below a folder with its bytes and permissions, and every folder with none.
    type Tree = BTreeMap<PathBuf, (Option<Vec<u8>>, u32)>;

    /// The demo world in a temp folder with the real writer and a history beside it; `apply` does what
    /// `apply_recorded` does without the app.
    struct Lab {
        _dir: tempfile::TempDir,
        world: DemoWorld,
        history: History,
        writer: FileWriter,
        _bin: tempfile::TempDir,
    }

    fn lab() -> Lab {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let history = History::open(dir.path());
        let bin = temp_config_dir();
        let writer = FileWriter::with_trash(
            WritePolicy::new(Vec::new()),
            TrashBin::Folder(bin.path().to_path_buf()),
        );
        Lab {
            _dir: dir,
            world,
            history,
            writer,
            _bin: bin,
        }
    }

    impl Lab {
        fn profile(&self) -> PathBuf {
            self.world.default_profile().dir().to_path_buf()
        }

        fn work(&self) -> PathBuf {
            self.world.work_profile().dir().to_path_buf()
        }

        fn tree(&self) -> Tree {
            tree(self.world.root())
        }

        fn apply(&self, plan: &Plan) -> Entry {
            let changes = plan.changes();
            let snapshot = Snapshot::take(&changes);
            plan.apply(&self.writer).unwrap();
            self.history
                .record(
                    snapshot,
                    &plan.summary,
                    &self.profile(),
                    None,
                    chrono::Utc::now(),
                )
                .unwrap()
        }

        fn revert_plan(&self, entry: &Entry) -> AppResult<Plan> {
            plan(&self.history, &entry.id, self.world.paths().home())
        }

        fn revert(&self, entry: &Entry) -> Entry {
            let reverting = self.revert_plan(entry).unwrap();
            self.apply(&reverting)
        }
    }

    fn tree(root: &Path) -> Tree {
        fn walk(dir: &Path, into: &mut Tree) {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if entry.file_type().unwrap().is_dir() {
                    into.insert(path.clone(), (None, 0));
                    walk(&path, into);
                } else {
                    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
                    into.insert(path.clone(), (Some(fs::read(&path).unwrap()), mode));
                }
            }
        }
        let mut found = Tree::new();
        walk(root, &mut found);
        found
    }

    fn plan_of(summary: &str, files: Vec<PlannedFile>) -> Plan {
        Plan {
            summary: summary.into(),
            files,
            cost: None,
        }
    }

    fn rewrite(path: &Path, text: &str) -> PlannedFile {
        let before = fs::read_to_string(path).unwrap();
        PlannedFile::write(
            path,
            "~/.claude/agents/code-reviewer.md".into(),
            &before,
            text,
        )
    }

    fn create(path: &Path, content: &str) -> PlannedFile {
        PlannedFile::create(path, "~/new.md".into(), "", content, "New file".into())
    }

    fn copy(from: &Path, to: &Path) -> PlannedFile {
        let bytes = fs::read(from).unwrap();
        PlannedFile::copy(from, to, "~/copy.md".into(), &bytes, "Copied".into())
    }

    fn delete(path: &Path) -> PlannedFile {
        PlannedFile::delete(path, &fs::read(path).unwrap())
    }

    fn rename(from: &Path, to: &Path) -> PlannedFile {
        let content = fs::read(from).unwrap();
        let shown = text(&content);
        PlannedFile {
            change: FileChange::Rename {
                from: from.to_path_buf(),
                to: to.to_path_buf(),
                expected: Fingerprint::of(&content),
            },
            diff: file_diff(to, "~/moved.md".into(), &shown, &shown),
            shown: true,
        }
    }

    /// Deletes every file below `folder`, then the folders, deepest first.
    fn deleting_folder(folder: &Path) -> Plan {
        let found = tree(folder);
        let mut files: Vec<PlannedFile> = found
            .iter()
            .filter_map(|(path, (content, _))| {
                content
                    .as_ref()
                    .map(|bytes| PlannedFile::delete(path, bytes))
            })
            .collect();
        let mut folders: Vec<PathBuf> = found
            .iter()
            .filter(|(_, (content, _))| content.is_none())
            .map(|(path, _)| path.clone())
            .chain([folder.to_path_buf()])
            .collect();
        folders.sort_by_key(|path| Reverse(path.components().count()));
        files.extend(folders.iter().map(|path| PlannedFile::remove_dir(path)));
        plan_of("Delete release-notes", files)
    }

    /// Copies every file below `from` to `to`, then deletes the sources and their folders.
    fn moving_folder(from: &Path, to: &Path) -> Plan {
        let found = tree(from);
        let files: Vec<(&PathBuf, &Vec<u8>)> = found
            .iter()
            .filter_map(|(path, (content, _))| content.as_ref().map(|bytes| (path, bytes)))
            .collect();
        let mut planned: Vec<PlannedFile> = files
            .iter()
            .map(|(path, bytes)| {
                let target = to.join(path.strip_prefix(from).unwrap());
                PlannedFile::copy(path, &target, "~/copy".into(), bytes, "Copied".into())
            })
            .collect();
        let mut removal = deleting_folder(from).files;
        planned.append(&mut removal);
        plan_of("Move release-notes", planned)
    }

    fn paths_of(plan: &Plan) -> Vec<PathBuf> {
        plan.changes()
            .iter()
            .map(|change| change.path().to_path_buf())
            .collect()
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    // revert per kind

    #[test]
    fn reverting_a_write_brings_the_file_back_byte_for_byte() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let before = lab.tree();
        let original = fs::read_to_string(&path).unwrap();
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        assert_eq!(reverting.summary, "Revert “Save Code reviewer”");
        assert_eq!(reverting.files.len(), 1);
        let diff = &reverting.files[0].diff;
        assert_eq!(diff.display_path, "~/.claude/agents/code-reviewer.md");
        assert_eq!(
            (diff.added, diff.removed),
            (original.split_inclusive('\n').count() as u32, 1)
        );
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_revert_puts_the_change_back() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));
        let reverted = lab.revert(&entry);

        lab.revert(&reverted);

        assert_eq!(fs::read_to_string(&path).unwrap(), "Replaced by a test.\n");
    }

    #[test]
    fn reverting_created_files_removes_them_and_the_folders_made_for_them_deepest_first() {
        let lab = lab();
        let skill = lab.profile().join("skills/new-skill");
        let before = lab.tree();
        let entry = lab.apply(&plan_of(
            "New skill new-skill",
            vec![
                create(&skill.join("references/a.md"), "a\n"),
                create(&skill.join("SKILL.md"), "skill\n"),
            ],
        ));

        let reverting = lab.revert_plan(&entry).unwrap();

        assert_eq!(
            paths_of(&reverting),
            [
                skill.join("SKILL.md"),
                skill.join("references/a.md"),
                skill.join("references"),
                skill.clone(),
            ]
        );
        let notes: Vec<Option<&str>> = reverting
            .files
            .iter()
            .filter(|file| file.shown)
            .map(|file| file.diff.note.as_deref())
            .collect();
        assert_eq!(notes, [Some("Removed again"), Some("Removed again")]);
        lab.apply(&reverting);
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_created_file_keeps_the_folder_that_was_already_there() {
        let lab = lab();
        let agents = lab.profile().join("agents");
        let before = lab.tree();
        let entry = lab.apply(&plan_of(
            "New agent planner",
            vec![create(&agents.join("planner.md"), "planner\n")],
        ));

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        assert_eq!(reverting.files.len(), 1);
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn a_folder_made_for_a_new_file_stays_when_something_else_landed_in_it() {
        let lab = lab();
        let skill = lab.profile().join("skills/new-skill");
        let entry = lab.apply(&plan_of(
            "New skill new-skill",
            vec![create(&skill.join("SKILL.md"), "skill\n")],
        ));
        fs::write(skill.join("notes.md"), "mine\n").unwrap();

        lab.revert(&entry);

        assert_eq!(names_in(&skill), ["notes.md"]);
        assert_eq!(
            fs::read_to_string(skill.join("notes.md")).unwrap(),
            "mine\n"
        );
    }

    #[test]
    fn reverting_a_copy_removes_the_copy_and_keeps_the_source() {
        let lab = lab();
        let agents = lab.profile().join("agents");
        let before = lab.tree();
        let entry = lab.apply(&plan_of(
            "Duplicate Code reviewer",
            vec![copy(
                &agents.join("code-reviewer.md"),
                &agents.join("copy/code-reviewer-copy.md"),
            )],
        ));

        lab.revert(&entry);

        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_deleted_script_and_a_deleted_binary_restores_their_bytes_and_modes() {
        let lab = lab();
        let script = lab.profile().join(SCRIPT);
        let logo = lab.profile().join("skills/release-notes/assets/logo.bin");
        fs::create_dir_all(logo.parent().unwrap()).unwrap();
        fs::write(&logo, BINARY).unwrap();
        fs::set_permissions(&logo, fs::Permissions::from_mode(0o600)).unwrap();
        let before = lab.tree();
        let entry = lab.apply(&plan_of(
            "Delete files",
            vec![delete(&script), delete(&logo)],
        ));
        assert!(!script.exists() && !logo.exists());

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        let notes: Vec<Option<&str>> = reverting
            .files
            .iter()
            .map(|file| file.diff.note.as_deref())
            .collect();
        assert_eq!(
            notes,
            [Some("Restored · not text, 5 bytes"), Some("Restored")]
        );
        assert_eq!(fs::read(&logo).unwrap(), BINARY);
        assert_eq!(
            fs::metadata(&script).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(
            fs::metadata(&logo).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_the_deletion_of_a_whole_folder_brings_back_its_files_and_folders() {
        let lab = lab();
        let folder = lab.profile().join("skills/release-notes");
        let before = lab.tree();
        let entry = lab.apply(&deleting_folder(&folder));
        assert!(!folder.exists());

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        assert!(
            reverting
                .changes()
                .iter()
                .all(|change| matches!(change, FileChange::Restore { .. }))
        );
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_folder_moved_to_the_trash_restores_its_files_with_bytes_and_modes() {
        let lab = lab();
        let folder = lab.profile().join("skills/release-notes");
        let before = lab.tree();
        let files: Vec<(PathBuf, Vec<u8>)> = tree(&folder)
            .into_iter()
            .filter_map(|(path, (content, _))| content.map(|bytes| (path, bytes)))
            .collect();
        let trashing = plan_of(
            "Delete release-notes",
            vec![PlannedFile::trash(
                &folder,
                &files,
                "~/.claude/skills/release-notes".into(),
                "",
                "Moved to the Trash".into(),
            )],
        );
        let entry = lab.apply(&trashing);
        assert!(!folder.exists());

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        assert!(
            reverting
                .changes()
                .iter()
                .all(|change| matches!(change, FileChange::Restore { .. }))
        );
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_move_between_profiles_puts_the_folder_back_and_removes_the_copies() {
        let lab = lab();
        let from = lab.profile().join("skills/release-notes");
        let to = lab.work().join("skills/relocated/release-notes");
        let before = lab.tree();
        let entry = lab.apply(&moving_folder(&from, &to));
        assert!(to.join("scripts/collect.sh").is_file() && !from.exists());

        lab.revert(&entry);

        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_rename_moves_the_file_back_and_removes_the_folder_made_for_it() {
        let lab = lab();
        let old = lab.profile().join(AGENT);
        let new = lab.profile().join("agents/reviewers/code-reviewer.md");
        let before = lab.tree();
        let entry = lab.apply(&plan_of("Rename Code reviewer", vec![rename(&old, &new)]));

        let reverting = lab.revert_plan(&entry).unwrap();
        lab.apply(&reverting);

        assert!(matches!(
            reverting.changes()[0],
            FileChange::Rename { from, to, .. } if from == &new && to == &old
        ));
        assert_eq!(
            reverting.files[0].diff.note.as_deref(),
            Some("Moved back from ~/.claude/agents/reviewers/code-reviewer.md")
        );
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_revert_that_restored_a_file_removes_it_again_and_then_restores_it_again() {
        let lab = lab();
        let script = lab.profile().join(SCRIPT);
        let before = lab.tree();
        let entry = lab.apply(&plan_of("Delete collect.sh", vec![delete(&script)]));
        let deleted = lab.tree();
        let restored = lab.revert(&entry);
        assert_eq!(lab.tree(), before);

        let removed_again = lab.revert(&restored);
        assert_eq!(lab.tree(), deleted);

        lab.revert(&removed_again);
        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn an_entry_of_every_kind_reverts_to_exactly_the_files_it_started_from() {
        let lab = lab();
        let agent = lab.profile().join(AGENT);
        let script = lab.profile().join(SCRIPT);
        let before = lab.tree();
        let entry = lab.apply(&plan_of(
            "Several changes",
            vec![
                rewrite(&agent, "Replaced by a test.\n"),
                create(&lab.profile().join("rules/fresh/style.md"), "style\n"),
                copy(
                    &lab.profile().join("skills/release-notes/template.md"),
                    &lab.profile().join("agents/copies/template-copy.md"),
                ),
                delete(&script),
            ],
        ));

        lab.revert(&entry);

        assert_eq!(lab.tree(), before);
    }

    #[test]
    fn reverting_a_removed_empty_folder_plans_nothing() {
        let lab = lab();
        let empty = lab.profile().join("skills/empty");
        fs::create_dir_all(&empty).unwrap();
        let entry = lab.apply(&plan_of(
            "Remove empty",
            vec![PlannedFile::remove_dir(&empty)],
        ));
        assert!(!empty.exists());

        let reverting = lab.revert_plan(&entry).unwrap();

        assert!(reverting.files.is_empty());
        assert!(!reverting.view("p".into()).changed);
    }

    // edge cases

    #[test]
    fn a_file_changed_since_a_write_refuses_the_revert_and_is_left_alone() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));
        fs::write(&path, "edited elsewhere\n").unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Conflict);
        assert_eq!(
            error.to_string(),
            "~/.claude/agents/code-reviewer.md changed since “Save Code reviewer”; reverting would lose that change"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "edited elsewhere\n");
    }

    #[test]
    fn a_file_deleted_since_a_write_refuses_the_revert() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));
        fs::remove_file(&path).unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Conflict);
    }

    #[test]
    fn a_created_or_copied_file_edited_since_refuses_the_revert() {
        let lab = lab();
        let agents = lab.profile().join("agents");
        let created = agents.join("planner.md");
        let copied = agents.join("reviewer-copy.md");
        let created_entry = lab.apply(&plan_of("New agent planner", vec![create(&created, "a\n")]));
        let copied_entry = lab.apply(&plan_of(
            "Duplicate Code reviewer",
            vec![copy(&agents.join("code-reviewer.md"), &copied)],
        ));
        fs::write(&created, "edited\n").unwrap();
        fs::write(&copied, "edited\n").unwrap();

        for (entry, name) in [
            (&created_entry, "planner"),
            (&copied_entry, "reviewer-copy"),
        ] {
            let error = lab.revert_plan(entry).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Conflict, "{name}");
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("~/.claude/agents/{name}.md changed since")),
                "{name}: {error}"
            );
        }
        assert_eq!(fs::read_to_string(&created).unwrap(), "edited\n");
        assert_eq!(fs::read_to_string(&copied).unwrap(), "edited\n");
    }

    #[test]
    fn a_deleted_file_made_again_with_other_content_refuses_the_revert() {
        let lab = lab();
        let script = lab.profile().join(SCRIPT);
        let entry = lab.apply(&plan_of("Delete collect.sh", vec![delete(&script)]));
        fs::write(&script, "#!/bin/sh\necho mine\n").unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Conflict);
        assert_eq!(
            fs::read_to_string(&script).unwrap(),
            "#!/bin/sh\necho mine\n"
        );
    }

    #[test]
    fn a_renamed_file_edited_since_refuses_the_revert() {
        let lab = lab();
        let old = lab.profile().join(AGENT);
        let new = lab.profile().join("agents/reviewers/code-reviewer.md");
        let entry = lab.apply(&plan_of("Rename Code reviewer", vec![rename(&old, &new)]));
        fs::write(&new, "edited\n").unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Conflict);
        assert!(!old.exists());
    }

    #[test]
    fn a_rename_whose_old_path_is_taken_again_refuses_the_revert_and_names_it() {
        let lab = lab();
        let old = lab.profile().join(AGENT);
        let new = lab.profile().join("agents/reviewers/code-reviewer.md");
        let entry = lab.apply(&plan_of("Rename Code reviewer", vec![rename(&old, &new)]));
        fs::write(&old, "a new agent\n").unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Conflict);
        assert_eq!(
            error.to_string(),
            "~/.claude/agents/code-reviewer.md exists again; reverting would replace it"
        );
        assert_eq!(fs::read_to_string(&old).unwrap(), "a new agent\n");
        assert!(new.is_file());
    }

    #[test]
    fn a_change_already_undone_by_hand_plans_nothing() {
        let lab = lab();
        let agent = lab.profile().join(AGENT);
        let script = lab.profile().join(SCRIPT);
        let created = lab.profile().join("rules/fresh/style.md");
        let old = lab.profile().join("notes/draft.md");
        let moved = lab.profile().join("notes/archive/draft.md");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "draft\n").unwrap();
        let original = fs::read(&agent).unwrap();
        let script_bytes = fs::read(&script).unwrap();
        let entry = lab.apply(&plan_of(
            "Several changes",
            vec![
                rewrite(&agent, "Replaced by a test.\n"),
                create(&created, "style\n"),
                delete(&script),
            ],
        ));
        let renamed = lab.apply(&plan_of("Rename draft", vec![rename(&old, &moved)]));
        fs::write(&agent, &original).unwrap();
        fs::remove_file(&created).unwrap();
        fs::write(&script, &script_bytes).unwrap();
        fs::rename(&moved, &old).unwrap();

        for entry in [&entry, &renamed] {
            let reverting = lab.revert_plan(entry).unwrap();
            assert!(reverting.files.is_empty(), "{}", entry.summary);
            assert!(!reverting.view("p".into()).changed, "{}", entry.summary);
        }
    }

    #[test]
    fn reverting_the_same_entry_twice_plans_nothing_the_second_time() {
        let lab = lab();
        let agent = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![
                rewrite(&agent, "Replaced by a test.\n"),
                create(&lab.profile().join("rules/fresh/style.md"), "style\n"),
            ],
        ));
        lab.revert(&entry);

        let again = lab.revert_plan(&entry).unwrap();

        assert!(again.files.is_empty());
    }

    #[test]
    fn an_unknown_or_malformed_id_is_not_found() {
        let lab = lab();
        let home = lab.world.paths().home();

        for id in ["0000000000000-deadbeef", "../../etc", "", "entry"] {
            let error = plan(&lab.history, id, home).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::NotFound, "{id}");
            assert_eq!(
                error.to_string(),
                "This change is no longer in the history",
                "{id}"
            );
        }
    }

    #[test]
    fn an_entry_that_was_cleared_cannot_be_reverted() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));

        lab.history.clear().unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NotFound);
        assert_eq!(fs::read_to_string(&path).unwrap(), "Replaced by a test.\n");
    }

    #[test]
    fn content_kept_for_a_revert_that_can_no_longer_be_read_is_an_io_error() {
        let lab = lab();
        let path = lab.profile().join(AGENT);
        let entry = lab.apply(&plan_of(
            "Save Code reviewer",
            vec![rewrite(&path, "Replaced by a test.\n")],
        ));
        fs::write(lab.history.before_path(&entry, 0), "tampered").unwrap();

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Io);
    }

    #[test]
    fn a_write_over_content_that_is_not_text_cannot_be_reverted_in_the_review() {
        let lab = lab();
        let path = lab.profile().join("notes.bin");
        fs::write(&path, BINARY).unwrap();
        let change = PlannedFile {
            change: FileChange::Write {
                path: path.clone(),
                expected: Fingerprint::of(&BINARY),
                content: "now text\n".into(),
            },
            diff: file_diff(&path, "~/.claude/notes.bin".into(), "", "now text\n"),
            shown: true,
        };
        let entry = lab.apply(&plan_of("Save notes", vec![change]));

        let error = lab.revert_plan(&entry).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Invalid);
        assert_eq!(
            error.to_string(),
            "Its content before this change isn't text"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "now text\n");
    }
}
