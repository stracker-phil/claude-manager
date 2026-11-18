//! Why and when an item loads, in a line under its facts, and what Claude Code assumes for the fields it leaves
//! unset (an agent's model and tools, who can invoke a skill or command).

use std::path::Path;

use super::properties::{Property, PropertyValue};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, ItemState};
use crate::scan::schema::schema;
use crate::scan::{
    Item, ItemType, MEMORY_INDEX_BYTES, MEMORY_INDEX_LINES, frontmatter, hook_adds_context,
};

const MEMORY_INDEX: &str = "MEMORY.md";
const MANUAL_ONLY: &str = "disable-model-invocation";
const USER_INVOCABLE: &str = "user-invocable";

/// When and why an item that loads does so; none for one that doesn't (its state note says why) or that never
/// reaches the context on its own (a settings file).
pub fn load_reason(listed: &EnvItem, scanned: &Item, home: &Path) -> Option<String> {
    if listed.state != ItemState::Active {
        return None;
    }
    let slug = &scanned.slug;
    Some(match scanned.item_type {
        ItemType::ClaudeMd if listed.cost.every_session == 0 => {
            let folder = scanned.path.as_deref().and_then(Path::parent)?;
            format!("Loads when Claude works in {}", tildify(home, folder))
        }
        ItemType::Rule if !scanned.paths.is_empty() => {
            format!("Loads when Claude works with {}", scanned.paths.join(", "))
        }
        ItemType::ClaudeMd | ItemType::Rule => "Loads at session start".into(),
        ItemType::MemoryNote if scanned.slug == MEMORY_INDEX => {
            format!(
                "The first {MEMORY_INDEX_LINES} lines (at most {} KB) load at session start",
                MEMORY_INDEX_BYTES / 1024
            )
        }
        ItemType::MemoryNote => "Claude reads it from the memory index when it needs it".into(),
        ItemType::Skill | ItemType::Command if listed.cost.every_session == 0 => {
            format!("Only loads when you run /{slug}")
        }
        ItemType::Skill | ItemType::Command => {
            "Its description loads at session start; the rest when Claude or you use it".into()
        }
        ItemType::Agent => {
            "Its description loads at session start; it runs in its own context when Claude hands it a task"
                .into()
        }
        ItemType::OutputStyle => "Loads at session start as the chosen output style".into(),
        ItemType::McpServer => "Its tools load at session start".into(),
        ItemType::Hook if hook_adds_context(slug) => format!(
            "Runs on {slug}; what it prints is added to the context, so its cost depends on the output"
        ),
        ItemType::Hook => format!("Runs on {slug}; not loaded into context"),
        ItemType::Settings => return None,
    })
}

/// Rows for what Claude Code assumes while a field is unset, shown muted after the fields.
pub fn derived_rows(item: &Item) -> Vec<Property> {
    let unset = |key: &str| frontmatter::text(&item.fields, key).is_empty();
    let mut rows = Vec::new();
    if item.item_type == ItemType::Agent {
        if unset("model") {
            rows.push(assumed(item.item_type, "model", "Inherits"));
        }
        if unset("tools") {
            rows.push(assumed(item.item_type, "tools", "All tools"));
        }
    }
    if matches!(item.item_type, ItemType::Skill | ItemType::Command) {
        rows.push(
            Property::new(
                "invocation",
                "Invocation",
                PropertyValue::text(invocation(item)),
            )
            .derived(),
        );
    }
    rows
}

fn assumed(item_type: ItemType, key: &str, value: &str) -> Property {
    let label = schema()
        .field(item_type, key)
        .map_or(key, |spec| spec.label.as_str());
    Property::field(key, label, PropertyValue::text(value)).derived()
}

/// Who can start a skill or command: Claude picks it by its description, the owner runs it with `/name`.
fn invocation(item: &Item) -> String {
    let manual_only = frontmatter::flag(&item.fields, MANUAL_ONLY);
    let described = !item.description.trim().is_empty();
    let user_invocable =
        !frontmatter::text(&item.fields, USER_INVOCABLE).eq_ignore_ascii_case("false");
    let claude_picks = described && !manual_only;
    match (claude_picks, user_invocable) {
        (true, true) => "Claude or you".into(),
        (true, false) => "Only Claude".into(),
        (false, _) => format!("Only you, with /{}", item.slug),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::*;
    use crate::cost::Cost;
    use crate::scan::{Field, Source};

    const HOME: &str = "/w/home";

    fn scanned(item_type: ItemType, slug: &str) -> Item {
        Item::new(Source::User, item_type, slug, slug.into(), slug.into())
    }

    fn field(key: &str, value: Value) -> Field {
        Field {
            key: key.into(),
            value,
        }
    }

    fn reason_with(item: &Item, every_session: u32, state: ItemState) -> Option<String> {
        let listed = EnvItem::new(
            item,
            Cost {
                every_session,
                when_used: 0,
            },
            state,
            None,
        );
        load_reason(&listed, item, Path::new(HOME))
    }

    fn reason(item_type: ItemType, slug: &str, every_session: u32) -> Option<String> {
        reason_with(&scanned(item_type, slug), every_session, ItemState::Active)
    }

    #[test]
    fn each_type_says_when_and_why_it_loads() {
        for (item_type, slug, every_session, expected) in [
            (
                ItemType::ClaudeMd,
                "CLAUDE.md",
                200,
                "Loads at session start",
            ),
            (ItemType::Rule, "style", 20, "Loads at session start"),
            (
                ItemType::Skill,
                "release-notes",
                30,
                "Its description loads at session start; the rest when Claude or you use it",
            ),
            (
                ItemType::Command,
                "standup",
                30,
                "Its description loads at session start; the rest when Claude or you use it",
            ),
            (
                ItemType::Agent,
                "reviewer",
                30,
                "Its description loads at session start; it runs in its own context when Claude hands it a task",
            ),
            (
                ItemType::OutputStyle,
                "concise",
                15,
                "Loads at session start as the chosen output style",
            ),
            (
                ItemType::McpServer,
                "docs",
                80,
                "Its tools load at session start",
            ),
            (
                ItemType::Hook,
                "Stop",
                0,
                "Runs on Stop; not loaded into context",
            ),
            (
                ItemType::MemoryNote,
                "debugging.md",
                5,
                "Claude reads it from the memory index when it needs it",
            ),
        ] {
            assert_eq!(
                reason(item_type, slug, every_session).as_deref(),
                Some(expected),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn a_hook_on_a_context_event_says_its_output_is_added_to_the_context() {
        for event in [
            "SessionStart",
            "UserPromptSubmit",
            "PostToolUse",
            "SubagentStart",
        ] {
            assert_eq!(
                reason(ItemType::Hook, event, 0),
                Some(format!(
                    "Runs on {event}; what it prints is added to the context, so its cost depends on the output"
                )),
                "{event}"
            );
        }
    }

    #[test]
    fn a_hook_on_another_event_is_not_loaded_into_context() {
        for event in ["Stop", "PreToolUse", "Notification"] {
            assert_eq!(
                reason(ItemType::Hook, event, 0),
                Some(format!("Runs on {event}; not loaded into context")),
                "{event}"
            );
        }
    }

    #[test]
    fn an_item_that_is_off_has_no_load_reason() {
        for state in [
            ItemState::Unavailable,
            ItemState::Disabled,
            ItemState::PluginDisabled,
        ] {
            assert_eq!(
                reason_with(&scanned(ItemType::Hook, "SessionStart"), 0, state),
                None,
                "{state:?}"
            );
        }
    }

    #[test]
    fn the_memory_index_says_how_much_of_it_loads() {
        assert_eq!(
            reason(ItemType::MemoryNote, "MEMORY.md", 5).as_deref(),
            Some("The first 200 lines (at most 25 KB) load at session start")
        );
    }

    #[test]
    fn a_settings_file_and_an_item_that_does_not_load_have_no_reason() {
        assert_eq!(reason(ItemType::Settings, "settings.json", 0), None);
        for state in [
            ItemState::Shadowed,
            ItemState::NeedsApproval,
            ItemState::InactiveStyle,
        ] {
            assert_eq!(
                reason_with(&scanned(ItemType::Rule, "style"), 20, state),
                None,
                "{state:?}"
            );
        }
    }

    #[test]
    fn a_rule_with_globs_names_them() {
        let rule = Item {
            paths: vec!["src/**".into(), "tests/**".into()],
            ..scanned(ItemType::Rule, "scoped")
        };

        assert_eq!(
            reason_with(&rule, 0, ItemState::Active).as_deref(),
            Some("Loads when Claude works with src/**, tests/**")
        );
    }

    #[test]
    fn a_nested_claude_md_loads_when_claude_works_in_its_folder() {
        let nested = Item {
            path: Some(PathBuf::from("/w/home/projects/app/packages/api/CLAUDE.md")),
            ..scanned(ItemType::ClaudeMd, "packages-api")
        };
        let pathless = scanned(ItemType::ClaudeMd, "packages-api");

        assert_eq!(
            reason_with(&nested, 0, ItemState::Active).as_deref(),
            Some("Loads when Claude works in ~/projects/app/packages/api")
        );
        assert_eq!(reason_with(&pathless, 0, ItemState::Active), None);
    }

    #[test]
    fn a_skill_or_command_that_costs_nothing_every_session_loads_only_when_run() {
        for item_type in [ItemType::Skill, ItemType::Command] {
            assert_eq!(
                reason(item_type, "release-notes", 0).as_deref(),
                Some("Only loads when you run /release-notes"),
                "{item_type:?}"
            );
        }
    }

    fn assumed(key: &str, label: &str, value: &str) -> Property {
        Property::field(key, label, PropertyValue::text(value)).derived()
    }

    #[test]
    fn an_agent_without_a_model_or_tools_inherits_the_model_and_gets_all_tools() {
        let agent = scanned(ItemType::Agent, "reviewer");

        assert_eq!(
            derived_rows(&agent),
            [
                assumed("model", "Model", "Inherits"),
                assumed("tools", "Tools", "All tools"),
            ]
        );
    }

    #[test]
    fn an_agent_only_gets_the_rows_for_the_fields_it_leaves_unset() {
        for (fields, expected) in [
            (
                vec![field("model", json!("opus"))],
                vec![assumed("tools", "Tools", "All tools")],
            ),
            (
                vec![field("tools", json!("Read, Grep"))],
                vec![assumed("model", "Model", "Inherits")],
            ),
            (
                vec![
                    field("model", json!("sonnet")),
                    field("tools", json!("Read")),
                ],
                vec![],
            ),
            (
                vec![field("model", json!("")), field("tools", json!("Read"))],
                vec![assumed("model", "Model", "Inherits")],
            ),
        ] {
            let agent = Item {
                fields: fields.clone(),
                ..scanned(ItemType::Agent, "reviewer")
            };

            assert_eq!(derived_rows(&agent), expected, "{fields:?}");
        }
    }

    #[test]
    fn a_skill_or_command_says_who_can_invoke_it() {
        for (description, fields, expected) in [
            ("Drafts notes.", vec![], "Claude or you"),
            (
                "Drafts notes.",
                vec![field("disable-model-invocation", json!(true))],
                "Only you, with /notes",
            ),
            ("", vec![], "Only you, with /notes"),
            ("  ", vec![], "Only you, with /notes"),
            (
                "Drafts notes.",
                vec![field("user-invocable", json!(false))],
                "Only Claude",
            ),
            (
                "Drafts notes.",
                vec![field("user-invocable", json!("false"))],
                "Only Claude",
            ),
            (
                "Drafts notes.",
                vec![field("user-invocable", json!(true))],
                "Claude or you",
            ),
            (
                "Drafts notes.",
                vec![
                    field("disable-model-invocation", json!(true)),
                    field("user-invocable", json!(false)),
                ],
                "Only you, with /notes",
            ),
        ] {
            for item_type in [ItemType::Skill, ItemType::Command] {
                let item = Item {
                    description: description.into(),
                    fields: fields.clone(),
                    ..scanned(item_type, "notes")
                };

                assert_eq!(
                    derived_rows(&item),
                    [
                        Property::new("invocation", "Invocation", PropertyValue::text(expected))
                            .derived()
                    ],
                    "{item_type:?} {description:?} {fields:?}"
                );
            }
        }
    }

    #[test]
    fn other_types_have_no_derived_rows() {
        for item_type in [
            ItemType::Rule,
            ItemType::ClaudeMd,
            ItemType::Hook,
            ItemType::McpServer,
            ItemType::OutputStyle,
            ItemType::Settings,
            ItemType::MemoryNote,
        ] {
            assert_eq!(
                derived_rows(&scanned(item_type, "x")),
                Vec::<Property>::new(),
                "{item_type:?}"
            );
        }
    }
}
