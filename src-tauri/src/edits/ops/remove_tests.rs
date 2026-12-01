use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::remove;
use super::tests::{Lab, Project, folder_row, lab, lab_in, read, snapshot, write};
use crate::cost::Cost;
use crate::edits::plan::Plan;
use crate::edits::plan::diff::LineKind;
use crate::edits::writer::{FileChange, FileWriter, Fingerprint, TrashBin, WritePolicy};
use crate::environment::profiles;
use crate::error::{AppResult, ErrorKind};
use crate::list::file_id;
use crate::scan::{ItemType, Source};

const EDIT_GROUP: &str =
    r#"{ "matcher": "Edit", "hooks": [{ "type": "command", "command": "echo edited" }] }"#;
const WRITE_GROUP: &str =
    r#"{ "matcher": "Write", "hooks": [{ "type": "command", "command": "echo written" }] }"#;
const STOP_GROUP: &str = r#"{ "hooks": [{ "type": "command", "command": "echo done" }] }"#;

fn hooks_file() -> String {
    format!(
        "{{\n  \"hooks\": {{\n    \"PostToolUse\": [\n      {EDIT_GROUP},\n      {WRITE_GROUP}\n    ],\n    \"Stop\": [\n      {STOP_GROUP}\n    ]\n  }}\n}}\n"
    )
}

/// `text` (pretty JSON, as the demo seed writes it) without the member at `path`.
fn without(text: &str, path: &[&str]) -> String {
    let mut value: Value = serde_json::from_str(text).unwrap();
    let (last, parents) = path.split_last().unwrap();
    let mut parent = &mut value;
    for key in parents {
        parent = &mut parent[*key];
    }
    parent.as_object_mut().unwrap().shift_remove(*last);
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
}

/// A writer with the app's policy that moves removed files into the folder `bin`.
fn writer_into(lab: &Lab, bin: &Path) -> FileWriter {
    let profiles = profiles::discover(lab.world.paths(), &lab.world.recents().profiles);
    FileWriter::with_trash(
        WritePolicy::for_paths(lab.world.paths(), &profiles),
        TrashBin::Folder(bin.to_path_buf()),
    )
}

fn plan_with(lab: &Lab, writer: &FileWriter, id: &str) -> AppResult<Plan> {
    lab.with_paths(lab.world.paths(), writer, |context| {
        remove::plan(context, id)
    })
}

fn changes(plan: &Plan) -> Vec<FileChange> {
    plan.files.iter().map(|file| file.change.clone()).collect()
}

/// The only change of `plan`, a write: its file and new text.
fn only_write(plan: &Plan) -> (PathBuf, String) {
    match changes(plan).as_slice() {
        [FileChange::Write { path, content, .. }] => (path.clone(), content.clone()),
        other => panic!("expected one write, got {other:?}"),
    }
}

fn fingerprints(folder: &Path, names: &[&str]) -> Vec<(PathBuf, Fingerprint)> {
    names
        .iter()
        .map(|name| {
            let path = folder.join(name);
            let bytes = fs::read(&path).unwrap();
            (path, Fingerprint::of(&bytes))
        })
        .collect()
}

fn hook_id(lab: &Lab, position: &str) -> String {
    let suffix = format!("#{position}");
    lab.id_where(|item| item.item_type == ItemType::Hook && item.id.ends_with(&suffix))
}

fn listed_cost(lab: &Lab, id: &str) -> Cost {
    lab.with(|context| {
        context
            .detail
            .environment
            .items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.cost)
            .expect("a listed item")
    })
}

// Files

#[test]
fn a_skill_goes_to_the_trash_as_one_folder_listing_every_file() {
    let lab = lab();
    let folder = lab.profile_dir().join("skills/release-notes");
    let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
    let name = lab.name_of(&id);

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.summary, format!("Move Skill {name} to the Trash"));
    assert_eq!(
        changes(&plan),
        vec![FileChange::Trash {
            path: folder.clone(),
            files: fingerprints(&folder, &["SKILL.md", "scripts/collect.sh", "template.md"]),
        }]
    );
    assert!(plan.files[0].shown);
}

#[test]
fn the_review_of_a_skill_shows_its_text_as_removed_with_the_folder_note() {
    let lab = lab();
    let skill_file = lab.profile_dir().join("skills/release-notes/SKILL.md");
    let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

    let plan = lab.plan_removal(&id).unwrap();

    let diff = &plan.files[0].diff;
    let text = read(&skill_file);
    assert_eq!(
        diff.note.as_deref(),
        Some("Moves to the Trash with its folder · 3 files")
    );
    assert_eq!(diff.display_path, lab.display(&skill_file));
    assert_eq!(diff.added, 0);
    assert_eq!(diff.removed as usize, text.lines().count());
    assert!(diff.lines.iter().all(|line| line.kind == LineKind::Removed));
    assert_eq!(
        diff.lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>(),
        text.lines().collect::<Vec<_>>()
    );
}

#[test]
fn a_skill_of_one_file_moves_to_the_trash_without_a_folder_note() {
    let lab = lab();
    let folder = lab.profile_dir().join("skills/meeting-summary");
    let id = lab.id_of(Source::User, ItemType::Skill, "meeting-summary");

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(
        changes(&plan),
        vec![FileChange::Trash {
            path: folder.clone(),
            files: fingerprints(&folder, &["SKILL.md"]),
        }]
    );
    assert_eq!(
        plan.files[0].diff.note.as_deref(),
        Some("Moves to the Trash")
    );
}

#[test]
fn a_rule_goes_to_the_trash_as_its_file() {
    let lab = lab();
    let file = lab.profile_dir().join("rules/commit-messages.md");
    let id = lab.id_at(&file);
    let name = lab.name_of(&id);

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.summary, format!("Move Rule {name} to the Trash"));
    assert_eq!(
        changes(&plan),
        vec![FileChange::Trash {
            path: file.clone(),
            files: vec![(file.clone(), Fingerprint::of(read(&file).as_bytes()))],
        }]
    );
    assert_eq!(
        plan.files[0].diff.note.as_deref(),
        Some("Moves to the Trash")
    );
}

#[test]
fn an_agent_and_a_command_go_to_the_trash_as_their_files() {
    let lab = lab();
    let profile = lab.profile_dir();

    for relative in ["agents/code-reviewer.md", "commands/standup.md"] {
        let file = profile.join(relative);
        let id = lab.id_at(&file);

        let plan = lab.plan_removal(&id).unwrap();

        assert_eq!(
            changes(&plan),
            vec![FileChange::Trash {
                path: file.clone(),
                files: vec![(file.clone(), Fingerprint::of(read(&file).as_bytes()))],
            }],
            "{relative}"
        );
    }
}

#[test]
fn the_file_row_of_an_item_plans_the_same_removal_as_its_item_row() {
    let lab = lab();
    let file = lab.profile_dir().join("rules/commit-messages.md");
    let by_item = lab.plan_removal(&lab.id_at(&file)).unwrap();

    let by_file = lab.plan_removal(&file_id(&file)).unwrap();

    assert_eq!(by_file.summary, by_item.summary);
    assert_eq!(changes(&by_file), changes(&by_item));
}

#[test]
fn a_nested_rule_also_removes_the_folders_it_would_leave_empty() {
    let lab = lab();
    let rules = lab.profile_dir().join("rules");
    let file = rules.join("a/b/deep.md");
    write(&file, "# Deep\n\n- Be deep.\n");
    let id = lab.id_at(&file);

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(
        changes(&plan),
        vec![
            FileChange::Trash {
                path: file.clone(),
                files: vec![(file.clone(), Fingerprint::of(b"# Deep\n\n- Be deep.\n"))],
            },
            FileChange::RemoveDir {
                path: rules.join("a/b")
            },
            FileChange::RemoveDir {
                path: rules.join("a")
            },
        ]
    );
    assert_eq!(
        plan.files.iter().map(|file| file.shown).collect::<Vec<_>>(),
        [true, false, false]
    );
}

#[test]
fn a_rule_in_the_type_folder_leaves_no_folder_to_remove() {
    let lab = lab();
    let id = lab.id_at(&lab.profile_dir().join("rules/typescript.md"));

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.files.len(), 1);
}

// MCP servers

#[test]
fn a_user_server_is_cut_out_of_the_global_config_and_nothing_else_changes() {
    let lab = lab();
    let file = lab.world.default_profile().global_config();
    let before = read(&file);
    let id = lab.id_of(Source::User, ItemType::McpServer, "docs-search");

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.summary, "Remove MCP server docs-search");
    assert_eq!(
        only_write(&plan),
        (file, without(&before, &["mcpServers", "docs-search"]))
    );
}

#[test]
fn a_local_server_is_cut_out_of_the_open_projects_entry() {
    let mut lab = lab();
    lab.selection.project = Some(lab.world.acme());
    let file = lab.world.default_profile().global_config();
    let before = read(&file);
    let project = lab.world.acme().to_string_lossy().into_owned();
    let id = lab.id_of(Source::ProjectLocal, ItemType::McpServer, "scratch-db");

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.summary, "Remove MCP server scratch-db");
    assert_eq!(
        only_write(&plan),
        (
            file,
            without(
                &before,
                &["projects", project.as_str(), "mcpServers", "scratch-db"]
            )
        )
    );
}

#[test]
fn a_project_server_is_cut_out_of_its_mcp_json_leaving_an_empty_object() {
    let lab = lab_in(Project::Northwind);
    let id = lab.id_of(Source::Project, ItemType::McpServer, "notes-index");

    let plan = lab.plan_removal(&id).unwrap();

    assert_eq!(plan.summary, "Remove MCP server notes-index");
    assert_eq!(
        only_write(&plan),
        (
            lab.world.northwind().join(".mcp.json"),
            "{\n  \"mcpServers\": {}\n}\n".to_string()
        )
    );
}

// Hooks

#[test]
fn a_matcher_group_is_cut_out_of_its_event_and_the_others_keep_their_place() {
    let lab = lab();
    let file = lab.profile_dir().join("settings.json");
    write(&file, &hooks_file());
    let all = hooks_file();

    for (position, name, expected) in [
        (
            "PostToolUse/0",
            "PostToolUse · Edit",
            all.replacen(&format!("{EDIT_GROUP},\n      "), "", 1),
        ),
        (
            "PostToolUse/1",
            "PostToolUse · Write",
            all.replacen(&format!(",\n      {WRITE_GROUP}"), "", 1),
        ),
    ] {
        let plan = lab.plan_removal(&hook_id(&lab, position)).unwrap();

        assert_eq!(plan.summary, format!("Remove Hook {name}"), "{position}");
        assert_eq!(only_write(&plan), (file.clone(), expected), "{position}");
    }
}

#[test]
fn the_only_group_of_an_event_takes_the_whole_event_with_it() {
    let lab = lab();
    let file = lab.profile_dir().join("settings.json");
    write(&file, &hooks_file());
    let expected = hooks_file().replacen(
        &format!(",\n    \"Stop\": [\n      {STOP_GROUP}\n    ]"),
        "",
        1,
    );

    let plan = lab.plan_removal(&hook_id(&lab, "Stop/0")).unwrap();

    assert_eq!(plan.summary, "Remove Hook Stop");
    assert_eq!(only_write(&plan), (file, expected));
}

// Refusals

#[test]
fn managed_and_plugin_items_are_read_only() {
    let lab = lab();
    let managed = lab.id_where(|item| item.source == Source::Managed && item.path.is_some());
    let plugin = lab.id_where(|item| {
        matches!(item.source, Source::Plugin { .. }) && item.item_type == ItemType::Skill
    });
    let before = lab.everything();

    for id in [managed, plugin] {
        assert_eq!(
            lab.plan_removal(&id).unwrap_err().kind(),
            ErrorKind::ReadOnly,
            "{id}"
        );
    }
    assert_eq!(lab.everything(), before);
}

#[test]
fn a_row_the_environment_does_not_have_is_invalid() {
    let lab = lab();
    let folder = folder_row(&lab.profile_dir().join("rules"));

    for id in ["user/skill/not-installed", folder.as_str(), ""] {
        assert_eq!(
            lab.plan_removal(id).unwrap_err().kind(),
            ErrorKind::Invalid,
            "{id}"
        );
    }
}

#[test]
fn a_skill_that_is_a_link_to_a_folder_is_invalid() {
    let lab = lab();
    let linked = lab.profile_dir().join("skills/meeting-summary");
    let elsewhere = lab.world.root().join("elsewhere-skill");
    fs::rename(&linked, &elsewhere).unwrap();
    symlink(&elsewhere, &linked).unwrap();
    let id = lab.id_of(Source::User, ItemType::Skill, "meeting-summary");
    let before = lab.everything();

    let err = lab.plan_removal(&id).unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Invalid);
    assert_eq!(lab.everything(), before);
}

#[test]
fn a_writer_policy_that_refuses_the_file_makes_the_removal_read_only() {
    let lab = lab();
    let bin = tempfile::tempdir().unwrap();
    let rule = lab.id_at(&lab.profile_dir().join("rules/commit-messages.md"));
    let server = lab.id_of(Source::User, ItemType::McpServer, "docs-search");
    let policies = [
        (
            "the profile folder",
            WritePolicy::new(vec![lab.profile_dir()]),
        ),
        ("every path", WritePolicy::refuse_all()),
    ];

    for (case, policy) in policies {
        let writer = FileWriter::with_trash(policy, TrashBin::Folder(bin.path().to_path_buf()));

        let refused = plan_with(&lab, &writer, &rule).unwrap_err();

        assert_eq!(refused.kind(), ErrorKind::ReadOnly, "{case}");
    }
    let writer = FileWriter::with_trash(
        WritePolicy::refuse_all(),
        TrashBin::Folder(bin.path().to_path_buf()),
    );
    assert_eq!(
        plan_with(&lab, &writer, &server).unwrap_err().kind(),
        ErrorKind::ReadOnly
    );
}

#[test]
fn a_server_that_changed_on_disk_since_the_scan_is_a_conflict() {
    let lab = lab();
    let file = lab.world.default_profile().global_config();
    let id = lab.id_of(Source::User, ItemType::McpServer, "docs-search");
    let edited = read(&file).replace("@example/docs-search-mcp", "@example/docs-search-mcp@2");
    assert_ne!(edited, read(&file));

    let err = lab.with(|context| {
        write(&file, &edited);
        remove::plan(context, &id).unwrap_err()
    });

    assert_eq!(err.kind(), ErrorKind::Conflict);
    assert_eq!(read(&file), edited);
}

#[test]
fn a_hook_that_changed_on_disk_since_the_scan_is_a_conflict() {
    let lab = lab();
    let file = lab.profile_dir().join("settings.json");
    write(&file, &hooks_file());
    let id = hook_id(&lab, "PostToolUse/1");
    let edited = hooks_file().replace("echo written", "echo rewritten");

    let err = lab.with(|context| {
        write(&file, &edited);
        remove::plan(context, &id).unwrap_err()
    });

    assert_eq!(err.kind(), ErrorKind::Conflict);
}

// Cost

#[test]
fn removing_an_item_takes_its_whole_cost_away() {
    let lab = lab();
    let skill = lab.id_of(Source::User, ItemType::Skill, "release-notes");
    let server = lab.id_of(Source::User, ItemType::McpServer, "docs-search");

    for id in [skill, server] {
        let cost = lab.plan_removal(&id).unwrap().cost.expect("a cost");

        assert_eq!(cost.before, listed_cost(&lab, &id), "{id}");
        assert_eq!(cost.after, Cost::default(), "{id}");
    }
}

// Apply

#[test]
fn applying_a_server_removal_changes_only_that_entry_in_the_file() {
    let lab = lab();
    let bin = tempfile::tempdir().unwrap();
    let writer = writer_into(&lab, bin.path());
    let file = lab.world.default_profile().global_config();
    let text = read(&file);
    let before = lab.everything();
    let id = lab.id_of(Source::User, ItemType::McpServer, "docs-search");
    let plan = plan_with(&lab, &writer, &id).unwrap();

    plan.apply(&writer).unwrap();

    let mut expected = before;
    expected.insert(
        file.strip_prefix(lab.world.root()).unwrap().to_path_buf(),
        Some(without(&text, &["mcpServers", "docs-search"]).into_bytes()),
    );
    assert_eq!(lab.everything(), expected);
    assert!(!read(&file).contains("docs-search"));
}

#[test]
fn applying_a_skill_removal_moves_its_folder_to_the_trash() {
    let lab = lab();
    let bin = tempfile::tempdir().unwrap();
    let writer = writer_into(&lab, bin.path());
    let folder = lab.profile_dir().join("skills/release-notes");
    let skill = snapshot(&folder);
    let mut expected = lab.everything();
    expected.retain(|path, _| {
        path.strip_prefix("home/.claude/skills/release-notes")
            .is_err()
    });
    let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
    let plan = plan_with(&lab, &writer, &id).unwrap();

    plan.apply(&writer).unwrap();

    assert!(!folder.exists());
    assert_eq!(lab.everything(), expected);
    assert_eq!(snapshot(&bin.path().join("release-notes")), skill);
}

#[test]
fn applying_a_nested_rule_removal_leaves_no_empty_folder_behind() {
    let lab = lab();
    let bin = tempfile::tempdir().unwrap();
    let writer = writer_into(&lab, bin.path());
    let file = lab.profile_dir().join("rules/a/b/deep.md");
    write(&file, "# Deep\n\n- Be deep.\n");
    let mut expected = lab.everything();
    expected.retain(|path, _| path.strip_prefix("home/.claude/rules/a").is_err());
    let id = lab.id_at(&file);
    let plan = plan_with(&lab, &writer, &id).unwrap();

    plan.apply(&writer).unwrap();

    assert_eq!(lab.everything(), expected);
    assert_eq!(read(&bin.path().join("deep.md")), "# Deep\n\n- Be deep.\n");
}
