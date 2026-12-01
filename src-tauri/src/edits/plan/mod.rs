//! A plan: the files a change writes, with the content each was planned against, shown as a diff with the cost
//! change and applied by id through the one writer (ADR 0007, ADR 0015). `store` holds plans by id; `apply`
//! checks every change before the first write and reports precisely what a failed apply left behind.

mod apply;
mod cost;
pub mod diff;
pub mod store;

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::edits::writer::{FileChange, FileWriter, Fingerprint};
use crate::error::AppResult;

pub use cost::{CostChange, cost_change, removal_cost, removal_cost_of_all};
use diff::{FileDiff, file_diff};

/// A change held until it is applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// What applying it does: `Save Release notes`.
    pub summary: String,
    pub files: Vec<PlannedFile>,
    pub cost: Option<CostChange>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedFile {
    pub change: FileChange,
    pub diff: FileDiff,
    /// `false`: hidden from the review; the file that replaces it says so.
    pub shown: bool,
}

impl PlannedFile {
    /// `path` changes from `before` to `after`; applying it conflicts when the file no longer holds `before`.
    pub fn write(path: &Path, display_path: String, before: &str, after: &str) -> Self {
        Self {
            change: FileChange::Write {
                path: path.to_path_buf(),
                expected: Fingerprint::of(before.as_bytes()),
                content: after.to_string(),
            },
            diff: file_diff(path, display_path, before, after),
            shown: true,
        }
    }

    /// A new file `path` with `content`; the review shows it as the change from `before` (empty for a file
    /// made from nothing, the source's text for a copy whose text changes) with `note`.
    pub fn create(
        path: &Path,
        display_path: String,
        before: &str,
        content: &str,
        note: String,
    ) -> Self {
        Self {
            change: FileChange::Create {
                path: path.to_path_buf(),
                content: content.to_string(),
            },
            diff: noted(file_diff(path, display_path, before, content), note),
            shown: true,
        }
    }

    /// A new file `to` with the bytes of `from` (`content`); a text file shows whole, unchanged.
    pub fn copy(
        from: &Path,
        to: &Path,
        display_path: String,
        content: &[u8],
        note: String,
    ) -> Self {
        let text = std::str::from_utf8(content).ok();
        let note = match text {
            Some(_) => note,
            None => format!("{note} · not text, {}", size_text(content.len())),
        };
        let text = text.unwrap_or_default();
        Self {
            change: FileChange::Copy {
                from: from.to_path_buf(),
                to: to.to_path_buf(),
                expected: Fingerprint::of(content),
            },
            diff: noted(file_diff(to, display_path, text, text), note),
            shown: true,
        }
    }

    /// Removes `path`, which holds `content`; not listed in the review (the file that replaces it says so).
    pub fn delete(path: &Path, content: &[u8]) -> Self {
        Self {
            change: FileChange::Delete {
                path: path.to_path_buf(),
                expected: Fingerprint::of(content),
            },
            diff: file_diff(path, String::new(), "", ""),
            shown: false,
        }
    }

    /// Moves `path` (a file, or a folder holding `files` with their bytes) to the Trash. The review shows
    /// `shown_text`, the item's own file, as removed, with `note`.
    pub fn trash(
        path: &Path,
        files: &[(PathBuf, Vec<u8>)],
        display_path: String,
        shown_text: &str,
        note: String,
    ) -> Self {
        Self {
            change: FileChange::Trash {
                path: path.to_path_buf(),
                files: files
                    .iter()
                    .map(|(file, bytes)| (file.clone(), Fingerprint::of(bytes)))
                    .collect(),
            },
            diff: noted(file_diff(path, display_path, shown_text, ""), note),
            shown: true,
        }
    }

    /// Removes the folder `path` when the plan left it empty; not listed in the review.
    pub fn remove_dir(path: &Path) -> Self {
        Self {
            change: FileChange::RemoveDir {
                path: path.to_path_buf(),
            },
            diff: file_diff(path, String::new(), "", ""),
            shown: false,
        }
    }

    /// A write that leaves the content as it is changes nothing; every other change does.
    fn changed(&self) -> bool {
        match self.change {
            FileChange::Write { .. } => self.diff.added > 0 || self.diff.removed > 0,
            _ => true,
        }
    }
}

/// `diff` with what happens to the file besides its lines.
pub(crate) fn noted(diff: FileDiff, note: String) -> FileDiff {
    FileDiff {
        note: Some(note),
        ..diff
    }
}

/// `12 KB`, `3 bytes`.
fn size_text(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// Where the result of a plan shows once it is applied: the file it made and the environment that lists it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Landing {
    pub path: PathBuf,
    pub profile: PathBuf,
    pub project: Option<PathBuf>,
    /// The place it went to: `User · Work`.
    pub label: String,
    /// The open environment lists it; otherwise Show opens that environment first.
    pub in_current: bool,
    /// What the toast says once it is applied: the plan's summary, with the place when it went elsewhere.
    pub message: String,
}

/// A plan as the review shows it.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub id: String,
    pub summary: String,
    pub files: Vec<FileDiff>,
    pub cost: Option<CostChange>,
    /// Some file would change; Apply is off otherwise.
    pub changed: bool,
}

impl Plan {
    pub fn view(&self, id: String) -> PlanView {
        PlanView {
            id,
            summary: self.summary.clone(),
            files: self
                .files
                .iter()
                .filter(|file| file.shown)
                .map(|file| file.diff.clone())
                .collect(),
            cost: self.cost.clone(),
            changed: self.files.iter().any(PlannedFile::changed),
        }
    }

    /// Writes every changed file through `writer`, in order, after checking each change would go through
    /// (`apply::apply`).
    pub fn apply(&self, writer: &FileWriter) -> AppResult<()> {
        apply::apply(&self.changes(), writer)
    }

    /// Whether it changes a file Claude Code reads MCP servers from (`.claude.json`, `.mcp.json`).
    pub fn changes_server_config(&self) -> bool {
        self.changes().iter().any(|change| {
            change
                .path()
                .file_name()
                .is_some_and(|name| name == ".claude.json" || name == ".mcp.json")
        })
    }

    /// The changes applying it makes, in order: every file's but a write that leaves the content as it is.
    pub fn changes(&self) -> Vec<&FileChange> {
        self.files
            .iter()
            .filter(|file| file.changed())
            .map(|file| &file.change)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::edits::writer::WritePolicy;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    fn writer() -> FileWriter {
        FileWriter::new(WritePolicy::new(Vec::new()))
    }

    fn plan_of(files: Vec<PlannedFile>) -> Plan {
        Plan {
            summary: "Save Release notes".into(),
            files,
            cost: None,
        }
    }

    fn planned(path: &Path, before: &str, after: &str) -> PlannedFile {
        PlannedFile::write(path, "~/note.md".into(), before, after)
    }

    #[test]
    fn applying_writes_the_planned_content() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old\n").unwrap();

        plan_of(vec![planned(&path, "old\n", "new\n")])
            .apply(&writer())
            .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new\n");
    }

    #[test]
    fn applying_conflicts_when_the_file_changed_after_planning_and_leaves_it_alone() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old\n").unwrap();
        let plan = plan_of(vec![planned(&path, "old\n", "new\n")]);
        fs::write(&path, "edited elsewhere\n").unwrap();

        let result = plan.apply(&writer());

        assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&path).unwrap(), "edited elsewhere\n");
    }

    #[test]
    fn applying_conflicts_when_the_file_was_deleted_after_planning() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old\n").unwrap();
        let plan = plan_of(vec![planned(&path, "old\n", "new\n")]);
        fs::remove_file(&path).unwrap();

        let result = plan.apply(&writer());

        assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict);
        assert!(!path.exists());
    }

    #[test]
    fn applying_refuses_before_the_first_write_when_a_later_file_is_stale() {
        let dir = temp_config_dir();
        let [first, second, third] = ["one.md", "two.md", "three.md"].map(|n| dir.path().join(n));
        for path in [&first, &second, &third] {
            fs::write(path, "old\n").unwrap();
        }
        let plan = plan_of(vec![
            planned(&first, "old\n", "new\n"),
            planned(&second, "old\n", "new\n"),
            planned(&third, "old\n", "new\n"),
        ]);
        fs::write(&second, "edited elsewhere\n").unwrap();

        let result = plan.apply(&writer());

        assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&first).unwrap(), "old\n");
        assert_eq!(fs::read_to_string(&second).unwrap(), "edited elsewhere\n");
        assert_eq!(fs::read_to_string(&third).unwrap(), "old\n");
    }

    fn created(path: &Path, content: &str) -> PlannedFile {
        PlannedFile::create(path, "~/new.md".into(), "", content, "New file".to_string())
    }

    fn copied(from: &Path, to: &Path, content: &str) -> PlannedFile {
        PlannedFile::copy(
            from,
            to,
            "~/copy.md".into(),
            content.as_bytes(),
            "Copied".to_string(),
        )
    }

    /// A file the plan can pre-check but not create: its folder is a file.
    fn uncreatable(dir: &Path) -> PlannedFile {
        let blocker = dir.join("blocker");
        fs::write(&blocker, "a file, not a folder").unwrap();
        created(&blocker.join("x.md"), "x")
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn applying_refuses_before_any_write_when_a_target_is_taken() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        let taken = dir.path().join("taken.md");
        let source = dir.path().join("source.md");
        let copy_target = dir.path().join("copy.md");
        fs::write(&note, "old\n").unwrap();
        fs::write(&taken, "mine\n").unwrap();
        fs::write(&source, "body\n").unwrap();

        for second in [
            created(&taken, "theirs\n"),
            copied(&source, &taken, "body\n"),
        ] {
            let plan = plan_of(vec![
                planned(&note, "old\n", "new\n"),
                copied(&source, &copy_target, "body\n"),
                second,
            ]);

            let result = plan.apply(&writer());

            assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict);
            assert_eq!(fs::read_to_string(&note).unwrap(), "old\n");
            assert_eq!(fs::read_to_string(&taken).unwrap(), "mine\n");
            assert!(!copy_target.exists());
        }
    }

    #[test]
    fn applying_refuses_before_any_write_when_a_copy_source_changed_or_is_gone() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        let source = dir.path().join("source.md");
        fs::write(&note, "old\n").unwrap();
        fs::write(&source, "body\n").unwrap();
        let plan = plan_of(vec![
            planned(&note, "old\n", "new\n"),
            copied(&source, &dir.path().join("copy.md"), "body\n"),
        ]);

        fs::write(&source, "edited elsewhere\n").unwrap();
        assert_eq!(
            plan.apply(&writer()).unwrap_err().kind(),
            ErrorKind::Conflict
        );
        fs::remove_file(&source).unwrap();
        assert_eq!(
            plan.apply(&writer()).unwrap_err().kind(),
            ErrorKind::Conflict
        );

        assert_eq!(fs::read_to_string(&note).unwrap(), "old\n");
        assert_eq!(names_in(dir.path()), ["note.md"]);
    }

    #[test]
    fn applying_refuses_before_any_write_when_a_later_file_is_in_a_read_only_place() {
        let dir = temp_config_dir();
        let managed = dir.path().join("managed");
        fs::create_dir_all(&managed).unwrap();
        let note = dir.path().join("note.md");
        fs::write(&note, "old\n").unwrap();
        let plan = plan_of(vec![
            planned(&note, "old\n", "new\n"),
            created(&managed.join("new.md"), "x\n"),
        ]);
        let writer = FileWriter::new(WritePolicy::new(vec![managed.clone()]));

        let result = plan.apply(&writer);

        assert_eq!(result.unwrap_err().kind(), ErrorKind::ReadOnly);
        assert_eq!(fs::read_to_string(&note).unwrap(), "old\n");
        assert!(names_in(&managed).is_empty());
    }

    #[test]
    fn a_failure_after_only_added_files_removes_them_and_says_nothing_was_changed() {
        let dir = temp_config_dir();
        let source = dir.path().join("source.md");
        fs::write(&source, "body\n").unwrap();
        let new = dir.path().join("new.md");
        let copy = dir.path().join("copy.md");
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            created(&new, "x\n"),
            copied(&source, &copy, "body\n"),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(error.to_string(), format!("{direct}. Nothing was changed."));
        assert_eq!(names_in(dir.path()), ["blocker", "source.md"]);
        assert_eq!(fs::read_to_string(&source).unwrap(), "body\n");
    }

    #[test]
    fn a_failure_removes_the_folders_it_made_for_added_files_and_keeps_older_ones() {
        let dir = temp_config_dir();
        let source = dir.path().join("source.md");
        fs::write(&source, "body\n").unwrap();
        let older = dir.path().join("older");
        fs::create_dir_all(&older).unwrap();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            created(&dir.path().join("fresh/deep/new.md"), "x\n"),
            copied(&source, &dir.path().join("other/deeper/copy.md"), "body\n"),
            created(&older.join("sub/new.md"), "y\n"),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(error.to_string(), format!("{direct}. Nothing was changed."));
        assert_eq!(names_in(dir.path()), ["blocker", "older", "source.md"]);
        assert!(names_in(&older).is_empty());
    }

    #[test]
    fn a_failure_after_a_saved_file_keeps_the_added_files_and_their_folders() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        fs::write(&note, "old\n").unwrap();
        let failing = uncreatable(dir.path());
        let plan = plan_of(vec![
            planned(&note, "old\n", "new\n"),
            created(&dir.path().join("fresh/new.md"), "x\n"),
            failing,
        ]);

        plan.apply(&writer()).unwrap_err();

        assert_eq!(
            fs::read_to_string(dir.path().join("fresh/new.md")).unwrap(),
            "x\n"
        );
    }

    #[test]
    fn a_failure_after_a_saved_file_keeps_everything_done_and_lists_it() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        let new = dir.path().join("new.md");
        fs::write(&note, "old\n").unwrap();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            planned(&note, "old\n", "new\n"),
            created(&new, "x\n"),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(
            error.to_string(),
            format!(
                "{direct}. It stopped there; already done: saved {}; created {}.",
                note.display(),
                new.display()
            )
        );
        assert_eq!(fs::read_to_string(&note).unwrap(), "new\n");
        assert_eq!(fs::read_to_string(&new).unwrap(), "x\n");
    }

    #[test]
    fn a_failure_after_a_move_lists_the_copy_and_the_removed_source() {
        let dir = temp_config_dir();
        let source = dir.path().join("source.md");
        let target = dir.path().join("target.md");
        fs::write(&source, "body\n").unwrap();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            copied(&source, &target, "body\n"),
            PlannedFile::delete(&source, b"body\n"),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(
            error.to_string(),
            format!(
                "{direct}. It stopped there; already done: copied {} to {}; removed {}.",
                source.display(),
                target.display(),
                source.display()
            )
        );
        assert!(!source.exists());
        assert_eq!(fs::read_to_string(&target).unwrap(), "body\n");
    }

    #[test]
    fn a_failure_of_the_first_change_reports_the_plain_error() {
        let dir = temp_config_dir();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();

        let error = plan_of(vec![failing]).apply(&writer()).unwrap_err();

        assert_eq!(error, direct);
    }

    #[test]
    fn a_move_copies_the_files_removes_the_sources_and_the_emptied_folder() {
        let dir = temp_config_dir();
        let old = dir.path().join("user/skills/deploy");
        let new = dir.path().join("work/skills/deploy");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("SKILL.md"), "skill\n").unwrap();
        fs::write(old.join("run.sh"), "echo\n").unwrap();
        let plan = plan_of(vec![
            copied(&old.join("SKILL.md"), &new.join("SKILL.md"), "skill\n"),
            copied(&old.join("run.sh"), &new.join("run.sh"), "echo\n"),
            PlannedFile::delete(&old.join("SKILL.md"), b"skill\n"),
            PlannedFile::delete(&old.join("run.sh"), b"echo\n"),
            PlannedFile::remove_dir(&old),
        ]);

        plan.apply(&writer()).unwrap();

        assert!(!old.exists());
        assert_eq!(names_in(&new), ["SKILL.md", "run.sh"]);
        assert_eq!(fs::read_to_string(new.join("run.sh")).unwrap(), "echo\n");
    }

    #[test]
    fn a_move_leaves_a_source_folder_that_still_holds_other_files() {
        let dir = temp_config_dir();
        let old = dir.path().join("rules/team");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("style.md"), "style\n").unwrap();
        fs::write(old.join("other.md"), "other\n").unwrap();
        let plan = plan_of(vec![
            copied(
                &old.join("style.md"),
                &dir.path().join("style.md"),
                "style\n",
            ),
            PlannedFile::delete(&old.join("style.md"), b"style\n"),
            PlannedFile::remove_dir(&old),
        ]);

        plan.apply(&writer()).unwrap();

        assert_eq!(names_in(&old), ["other.md"]);
    }

    #[test]
    fn a_copy_from_a_read_only_source_is_applied() {
        let dir = temp_config_dir();
        let managed = dir.path().join("plugins");
        fs::create_dir_all(&managed).unwrap();
        let source = managed.join("skill.md");
        let target = dir.path().join("skill-copy.md");
        fs::write(&source, "body\n").unwrap();
        let writer = FileWriter::new(WritePolicy::new(vec![managed]));

        plan_of(vec![copied(&source, &target, "body\n")])
            .apply(&writer)
            .unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "body\n");
        assert_eq!(fs::read_to_string(&source).unwrap(), "body\n");
    }

    #[test]
    fn creating_a_new_file_through_a_plan_writes_its_content() {
        let dir = temp_config_dir();
        let path = dir.path().join("skills/new/SKILL.md");

        plan_of(vec![created(&path, "---\nname: new\n---\n")])
            .apply(&writer())
            .unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "---\nname: new\n---\n");
    }

    #[test]
    fn the_view_lists_only_the_files_the_review_shows_and_still_counts_the_rest_as_changes() {
        let dir = Path::new("/w");
        let plan = plan_of(vec![
            copied(&dir.join("a.md"), &dir.join("b.md"), "body\n"),
            PlannedFile::delete(&dir.join("a.md"), b"body\n"),
            PlannedFile::remove_dir(&dir.join("old")),
        ]);
        let only_hidden = plan_of(vec![
            PlannedFile::delete(&dir.join("a.md"), b"body\n"),
            PlannedFile::remove_dir(&dir.join("old")),
        ]);

        let view = plan.view("p".into());

        assert_eq!(
            view.files
                .iter()
                .map(|f| f.path.clone())
                .collect::<Vec<_>>(),
            [PathBuf::from("/w/b.md")]
        );
        assert!(view.changed);
        let hidden = only_hidden.view("p".into());
        assert!(hidden.files.is_empty());
        assert!(hidden.changed);
    }

    #[test]
    fn a_new_file_or_a_copy_is_a_change_even_when_its_text_adds_no_lines() {
        let dir = Path::new("/w");
        for file in [
            created(&dir.join("empty.md"), ""),
            copied(&dir.join("a.md"), &dir.join("b.md"), "body\n"),
            copied(&dir.join("a.md"), &dir.join("b.md"), ""),
        ] {
            let plan = plan_of(vec![file]);
            assert!(plan.view("p".into()).changed, "{:?}", plan.files[0].change);
        }
    }

    #[test]
    fn a_planned_new_file_is_a_create_shown_as_the_change_from_its_before_text() {
        let path = Path::new("/w/new.md");

        let from_nothing = PlannedFile::create(
            path,
            "~/new.md".into(),
            "",
            "a\nb\n",
            "New file".to_string(),
        );
        let from_source = PlannedFile::create(
            path,
            "~/new.md".into(),
            "a\nb\n",
            "a\nc\n",
            "Copied from ~/old.md".to_string(),
        );

        assert_eq!(
            from_nothing.change,
            FileChange::Create {
                path: path.to_path_buf(),
                content: "a\nb\n".into()
            }
        );
        assert!(from_nothing.shown);
        assert_eq!(from_nothing.diff.display_path, "~/new.md");
        assert_eq!(from_nothing.diff.note.as_deref(), Some("New file"));
        assert_eq!((from_nothing.diff.added, from_nothing.diff.removed), (2, 0));
        assert_eq!((from_source.diff.added, from_source.diff.removed), (1, 1));
        assert_eq!(
            from_source.diff.note.as_deref(),
            Some("Copied from ~/old.md")
        );
    }

    #[test]
    fn a_planned_copy_shows_the_text_whole_and_unchanged_with_its_note() {
        let (from, to) = (Path::new("/w/a.md"), Path::new("/w/b.md"));

        let file = PlannedFile::copy(
            from,
            to,
            "~/b.md".into(),
            b"one\ntwo\n",
            "Copied".to_string(),
        );

        assert_eq!(
            file.change,
            FileChange::Copy {
                from: from.to_path_buf(),
                to: to.to_path_buf(),
                expected: Fingerprint::of(b"one\ntwo\n"),
            }
        );
        assert!(file.shown);
        assert_eq!(file.diff.path, to);
        assert_eq!(file.diff.lines.len(), 2);
        assert_eq!((file.diff.added, file.diff.removed), (0, 0));
        assert_eq!(file.diff.note.as_deref(), Some("Copied"));
    }

    #[test]
    fn a_planned_copy_of_a_file_that_is_not_text_says_so_with_its_size() {
        let (from, to) = (Path::new("/w/a.bin"), Path::new("/w/b.bin"));

        for (size, expected) in [
            (3, "Copied · not text, 3 bytes"),
            (1023, "Copied · not text, 1023 bytes"),
            (1024, "Copied · not text, 1 KB"),
            (1025, "Copied · not text, 2 KB"),
            (5000, "Copied · not text, 5 KB"),
        ] {
            let mut bytes = vec![b'x'; size];
            bytes[0] = 0xff;

            let file = PlannedFile::copy(from, to, "~/b.bin".into(), &bytes, "Copied".to_string());

            assert_eq!(file.diff.note.as_deref(), Some(expected), "{size}");
            assert!(file.diff.lines.is_empty(), "{size}");
            assert_eq!(
                file.change,
                FileChange::Copy {
                    from: from.to_path_buf(),
                    to: to.to_path_buf(),
                    expected: Fingerprint::of(&bytes),
                },
                "{size}"
            );
        }
    }

    #[test]
    fn a_planned_delete_and_a_planned_folder_removal_are_hidden_from_the_review() {
        let path = Path::new("/w/old.md");

        let delete = PlannedFile::delete(path, b"body\n");
        let folder = PlannedFile::remove_dir(Path::new("/w/old"));

        assert_eq!(
            delete.change,
            FileChange::Delete {
                path: path.to_path_buf(),
                expected: Fingerprint::of(b"body\n"),
            }
        );
        assert_eq!(
            folder.change,
            FileChange::RemoveDir {
                path: PathBuf::from("/w/old")
            }
        );
        assert!(!delete.shown);
        assert!(!folder.shown);
        assert_eq!(delete.diff.note, None);
    }

    #[test]
    fn a_landing_serializes_with_the_names_the_page_reads() {
        let landing = Landing {
            path: PathBuf::from("/w/home/.claude/skills/deploy/SKILL.md"),
            profile: PathBuf::from("/w/home/.claude"),
            project: None,
            label: "User · Default".into(),
            in_current: true,
            message: "Created skill deploy".into(),
        };

        assert_eq!(
            serde_json::to_value(&landing).unwrap(),
            serde_json::json!({
                "path": "/w/home/.claude/skills/deploy/SKILL.md",
                "profile": "/w/home/.claude",
                "project": null,
                "label": "User · Default",
                "inCurrent": true,
                "message": "Created skill deploy",
            })
        );
    }

    #[test]
    fn a_file_planned_without_a_change_is_not_written() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "same\n").unwrap();
        let plan = plan_of(vec![planned(&path, "same\n", "same\n")]);
        fs::write(&path, "edited elsewhere\n").unwrap();

        plan.apply(&writer()).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "edited elsewhere\n");
    }

    #[test]
    fn applying_into_a_read_only_place_is_refused_and_writes_nothing() {
        let dir = temp_config_dir();
        let managed = dir.path().join("managed");
        fs::create_dir_all(&managed).unwrap();
        let path = managed.join("managed-settings.json");
        fs::write(&path, "{}\n").unwrap();
        let plan = plan_of(vec![planned(&path, "{}\n", "{ }\n")]);
        let writer = FileWriter::new(WritePolicy::new(vec![managed]));

        let result = plan.apply(&writer);

        assert_eq!(result.unwrap_err().kind(), ErrorKind::ReadOnly);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
    }

    #[test]
    fn applying_while_the_real_files_are_read_only_is_refused_and_writes_nothing() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old\n").unwrap();
        let plan = plan_of(vec![planned(&path, "old\n", "new\n")]);

        let result = plan.apply(&FileWriter::new(WritePolicy::refuse_all()));

        assert_eq!(result.unwrap_err().kind(), ErrorKind::ReadOnly);
        assert_eq!(fs::read_to_string(&path).unwrap(), "old\n");
    }

    #[test]
    fn the_view_names_the_plan_and_says_whether_anything_changes() {
        let path = PathBuf::from("/w/note.md");
        let changing = plan_of(vec![planned(&path, "old\n", "new\n")]);
        let unchanged = plan_of(vec![planned(&path, "same\n", "same\n")]);
        let empty = plan_of(Vec::new());

        let view = changing.view("plan-1".into());

        assert_eq!(
            (view.id.as_str(), view.summary.as_str()),
            ("plan-1", "Save Release notes")
        );
        assert_eq!(view.files.len(), 1);
        assert!(view.changed);
        assert!(!unchanged.view("p".into()).changed);
        assert!(!empty.view("p".into()).changed);
    }

    #[test]
    fn a_plan_view_serializes_with_the_names_the_page_reads() {
        let path = PathBuf::from("/w/note.md");
        let plan = plan_of(vec![planned(&path, "old\n", "new\n")]);

        let json = serde_json::to_value(plan.view("plan-1".into())).unwrap();

        assert_eq!(json["id"], "plan-1");
        assert_eq!(json["summary"], "Save Release notes");
        assert_eq!(json["cost"], serde_json::Value::Null);
        assert_eq!(json["changed"], true);
        assert_eq!(json["files"][0]["displayPath"], "~/note.md");
        assert_eq!(json["files"][0]["path"], "/w/note.md");
        assert_eq!(
            json.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<std::collections::BTreeSet<_>>(),
            ["changed", "cost", "files", "id", "summary"]
                .map(String::from)
                .into()
        );
    }

    fn restored(from: &Path, to: &Path, content: &str, mode: u32) -> PlannedFile {
        PlannedFile {
            change: FileChange::Restore {
                from: from.to_path_buf(),
                to: to.to_path_buf(),
                expected: Fingerprint::of(content.as_bytes()),
                mode,
            },
            diff: file_diff(to, "~/back.md".into(), "", content),
            shown: true,
        }
    }

    #[test]
    fn the_changes_of_a_plan_skip_a_write_that_changes_nothing_and_keep_the_order_of_the_rest() {
        let dir = Path::new("/w");
        let plan = plan_of(vec![
            planned(&dir.join("same.md"), "same\n", "same\n"),
            created(&dir.join("new.md"), "x\n"),
            planned(&dir.join("note.md"), "old\n", "new\n"),
            PlannedFile::delete(&dir.join("old.md"), b"body\n"),
            PlannedFile::remove_dir(&dir.join("old")),
        ]);

        assert_eq!(
            plan.changes(),
            [
                &plan.files[1].change,
                &plan.files[2].change,
                &plan.files[3].change,
                &plan.files[4].change,
            ]
        );
    }

    #[test]
    fn a_plan_that_changes_a_server_config_file_says_so() {
        for (path, before, after) in [
            ("/home/demo/.claude.json", "{}\n", "{ }\n"),
            ("/work/app/.mcp.json", "{}\n", "{ }\n"),
        ] {
            let plan = plan_of(vec![planned(Path::new(path), before, after)]);

            assert!(plan.changes_server_config(), "{path}");
        }
    }

    #[test]
    fn a_plan_that_creates_a_server_config_file_says_so() {
        let plan = plan_of(vec![created(Path::new("/work/app/.mcp.json"), "{}\n")]);

        assert!(plan.changes_server_config());
    }

    #[test]
    fn a_server_config_file_among_other_changes_is_found() {
        let plan = plan_of(vec![
            planned(Path::new("/work/app/note.md"), "old\n", "new\n"),
            planned(Path::new("/work/app/.mcp.json"), "{}\n", "{ }\n"),
        ]);

        assert!(plan.changes_server_config());
    }

    #[test]
    fn a_plan_that_touches_only_other_files_does_not_change_the_server_config() {
        let skill = Path::new("/home/demo/.claude/skills/deploy");
        let skill_file = skill.join("SKILL.md");
        let trash = PlannedFile::trash(
            skill,
            &[(skill_file.clone(), b"body\n".to_vec())],
            "~/.claude/skills/deploy".into(),
            "body\n",
            "Moved to the Trash".into(),
        );
        let trashed_skill = plan_of(vec![trash]);
        let settings = plan_of(vec![planned(
            Path::new("/home/demo/.claude/settings.json"),
            "{}\n",
            "{ }\n",
        )]);

        assert!(!trashed_skill.changes_server_config());
        assert!(!settings.changes_server_config());
        assert!(!plan_of(Vec::new()).changes_server_config());
    }

    #[test]
    fn a_write_to_a_server_config_file_that_changes_nothing_is_not_a_server_config_change() {
        let plan = plan_of(vec![planned(
            Path::new("/work/app/.mcp.json"),
            "{}\n",
            "{}\n",
        )]);

        assert!(!plan.changes_server_config());
    }

    #[test]
    fn a_restore_through_a_plan_puts_the_file_back_with_its_mode() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_config_dir();
        let kept = dir.path().join("kept.before");
        let target = dir.path().join("skills/deploy/run.sh");
        fs::write(&kept, "echo deploy\n").unwrap();

        plan_of(vec![restored(&kept, &target, "echo deploy\n", 0o755)])
            .apply(&writer())
            .unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "echo deploy\n");
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
    }

    #[test]
    fn a_failure_after_only_a_restore_takes_it_back_with_its_folders() {
        let dir = temp_config_dir();
        let kept = dir.path().join("kept.before");
        fs::write(&kept, "body\n").unwrap();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            restored(
                &kept,
                &dir.path().join("fresh/deep/back.md"),
                "body\n",
                0o644,
            ),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(error.to_string(), format!("{direct}. Nothing was changed."));
        assert_eq!(names_in(dir.path()), ["blocker", "kept.before"]);
    }

    #[test]
    fn a_failure_after_a_saved_file_and_a_restore_keeps_both_and_lists_them() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        let kept = dir.path().join("kept.before");
        let back = dir.path().join("back.md");
        fs::write(&note, "old\n").unwrap();
        fs::write(&kept, "body\n").unwrap();
        let failing = uncreatable(dir.path());
        let direct = writer().apply(&failing.change).unwrap_err();
        let plan = plan_of(vec![
            planned(&note, "old\n", "new\n"),
            restored(&kept, &back, "body\n", 0o644),
            failing,
        ]);

        let error = plan.apply(&writer()).unwrap_err();

        assert_eq!(
            error.to_string(),
            format!(
                "{direct}. It stopped there; already done: saved {}; restored {}.",
                note.display(),
                back.display()
            )
        );
        assert_eq!(fs::read_to_string(&note).unwrap(), "new\n");
        assert_eq!(fs::read_to_string(&back).unwrap(), "body\n");
    }

    /// A rename into new folders that passes the pre-check and fails once they exist: the file name is too long.
    fn failing_rename(from: &Path, folder: &Path) -> PlannedFile {
        let to = folder.join(format!("{}.md", "x".repeat(300)));
        PlannedFile {
            change: FileChange::Rename {
                from: from.to_path_buf(),
                to: to.clone(),
                expected: Fingerprint::of(b"body\n"),
            },
            diff: file_diff(&to, "~/moved.md".into(), "body\n", "body\n"),
            shown: true,
        }
    }

    #[test]
    fn a_rename_that_fails_after_making_its_folders_leaves_no_empty_folders_behind() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        fs::write(&note, "body\n").unwrap();
        let folder = dir.path().join("fresh/deep");

        let alone = plan_of(vec![failing_rename(&note, &folder)])
            .apply(&writer())
            .unwrap_err();
        let after_a_new_file = plan_of(vec![
            created(&dir.path().join("new.md"), "x\n"),
            failing_rename(&note, &folder),
        ])
        .apply(&writer())
        .unwrap_err();

        assert_eq!(alone.kind(), ErrorKind::Io);
        assert!(!alone.to_string().contains("made the folder"), "{alone}");
        assert_eq!(after_a_new_file.kind(), ErrorKind::Io);
        assert!(
            after_a_new_file
                .to_string()
                .ends_with(". Nothing was changed."),
            "{after_a_new_file}"
        );
        assert_eq!(names_in(dir.path()), ["note.md"]);
        assert_eq!(fs::read_to_string(&note).unwrap(), "body\n");
    }

    #[test]
    fn applying_refuses_before_any_write_when_a_restore_target_is_taken_or_its_source_changed() {
        let dir = temp_config_dir();
        let note = dir.path().join("note.md");
        let kept = dir.path().join("kept.before");
        let taken = dir.path().join("taken.md");
        fs::write(&note, "old\n").unwrap();
        fs::write(&kept, "body\n").unwrap();
        fs::write(&taken, "mine\n").unwrap();

        for (name, restore) in [
            ("taken target", restored(&kept, &taken, "body\n", 0o644)),
            (
                "stale source",
                restored(
                    &kept,
                    &dir.path().join("back.md"),
                    "planned against\n",
                    0o644,
                ),
            ),
        ] {
            let plan = plan_of(vec![planned(&note, "old\n", "new\n"), restore]);

            let result = plan.apply(&writer());

            assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict, "{name}");
            assert_eq!(fs::read_to_string(&note).unwrap(), "old\n", "{name}");
            assert_eq!(fs::read_to_string(&taken).unwrap(), "mine\n", "{name}");
        }
        assert_eq!(names_in(dir.path()), ["kept.before", "note.md", "taken.md"]);
    }
}
