//! A plan: the files a change writes, with the content each was planned against, shown as a diff with the cost
//! change and applied by id through the one writer (ADR 0007, ADR 0015). `store` holds plans by id.

mod cost;
pub mod diff;
pub mod store;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::edits::writer::{FileChange, FileWriter, Fingerprint};
use crate::error::AppResult;

pub use cost::{CostChange, cost_change};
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
        }
    }

    fn changed(&self) -> bool {
        self.diff.added > 0 || self.diff.removed > 0
    }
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
            files: self.files.iter().map(|file| file.diff.clone()).collect(),
            cost: self.cost.clone(),
            changed: self.files.iter().any(PlannedFile::changed),
        }
    }

    /// Writes every changed file through `writer`, in order; stops at the first refusal.
    pub fn apply(&self, writer: &FileWriter) -> AppResult<()> {
        for file in self.files.iter().filter(|file| file.changed()) {
            writer.apply(&file.change)?;
        }
        Ok(())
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
    fn applying_stops_at_the_first_refusal_and_keeps_what_was_written_before_it() {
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
        assert_eq!(fs::read_to_string(&first).unwrap(), "new\n");
        assert_eq!(fs::read_to_string(&second).unwrap(), "edited elsewhere\n");
        assert_eq!(fs::read_to_string(&third).unwrap(), "old\n");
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
}
