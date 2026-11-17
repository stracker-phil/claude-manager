//! The second line of an item's row: its own description, an MCP connector's status, or else how its type loads; and
//! the group note that says once what several rows would repeat.

use serde_json::Value;

use crate::environment::EnvItem;
use crate::scan::{Item, ItemType, Source, hook_adds_context};

/// What an item's row says below its name.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    /// A connector that failed to connect.
    pub warning: bool,
    /// The item's own words; otherwise how its type loads, which a group note may say for several rows.
    pub own: bool,
}

/// The line of `item`; `scanned` is its scan, which holds a connector's status.
pub fn item_line(item: &EnvItem, scanned: Option<&Item>) -> Line {
    if let Some(status) = scanned.and_then(connector_status) {
        return status;
    }
    let description = item.description.trim();
    if description.is_empty() {
        Line {
            text: load_text(item),
            warning: false,
            own: false,
        }
    } else {
        Line {
            text: description.to_string(),
            warning: false,
            own: true,
        }
    }
}

/// `claude.ai connector · Connected`, `Built-in · Failed to connect · <issue>`, from what `claude mcp list` reported.
fn connector_status(item: &Item) -> Option<Line> {
    if item.source != Source::Connectors {
        return None;
    }
    let config = item.config.as_ref()?;
    let text_of = |key: &str| config.get(key).and_then(Value::as_str).unwrap_or("");
    let kind = if text_of("transport") == "connector" {
        "claude.ai connector"
    } else {
        "Built-in"
    };
    let mut text = match text_of("status") {
        "" => kind.to_string(),
        status => format!("{kind} · {status}"),
    };
    let issue = text_of("issue");
    if !issue.is_empty() {
        text = format!("{text} · {issue}");
    }
    Some(Line {
        text,
        warning: text_of("health") == "failed",
        own: true,
    })
}

/// How an item without a description loads.
fn load_text(item: &EnvItem) -> String {
    match item.item_type {
        ItemType::Rule if !item.paths.is_empty() => {
            format!("Loads when Claude works with {}", item.paths.join(", "))
        }
        ItemType::ClaudeMd | ItemType::Rule => "Loads every session".into(),
        ItemType::Skill | ItemType::Command => {
            "Its description loads every session, the rest when used".into()
        }
        ItemType::Agent => "Its description loads every session; it runs in its own context".into(),
        ItemType::Hook if hook_adds_context(&item.slug) => {
            format!("Runs on {}; adds its output to the context", item.slug)
        }
        ItemType::Hook => format!("Runs on {}; not loaded into context", item.slug),
        ItemType::McpServer => "Its tools load every session".into(),
        ItemType::OutputStyle => "Loads every session while it is the chosen style".into(),
        ItemType::Settings => "Not loaded into context".into(),
        ItemType::MemoryNote if item.cost.every_session > 0 => "Loads every session".into(),
        ItemType::MemoryNote => "Claude reads it when it needs it".into(),
    }
}

/// The text the rows without their own words share, when two or more do; their rows then leave it out.
pub fn shared_note(lines: &[Line]) -> Option<String> {
    let mut explained = lines.iter().filter(|line| !line.own);
    let first = explained.next()?;
    let mut count = 1;
    for line in explained {
        if line.text != first.text {
            return None;
        }
        count += 1;
    }
    (count >= 2).then(|| first.text.clone())
}

/// The row's second line: why it is grayed first, then its line unless the group note says it.
pub fn row_text(reason: Option<&str>, line: &Line, shared: Option<&str>) -> String {
    let repeated = !line.own && shared == Some(line.text.as_str());
    let own = (!repeated).then_some(line.text.as_str());
    [reason, own]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::cost::Cost;
    use crate::environment::ItemState;

    fn line(text: &str, own: bool) -> Line {
        Line {
            text: text.into(),
            warning: false,
            own,
        }
    }

    fn hook_on(event: &str) -> EnvItem {
        let item = Item::new(
            Source::User,
            ItemType::Hook,
            event,
            event.into(),
            event.into(),
        );
        EnvItem::new(
            &item,
            Cost {
                every_session: 0,
                when_used: 0,
            },
            ItemState::Active,
            None,
        )
    }

    #[test]
    fn a_hook_without_a_description_says_whether_its_output_reaches_the_context() {
        for (event, expected) in [
            (
                "SessionStart",
                "Runs on SessionStart; adds its output to the context",
            ),
            (
                "UserPromptSubmit",
                "Runs on UserPromptSubmit; adds its output to the context",
            ),
            (
                "PostToolUse",
                "Runs on PostToolUse; adds its output to the context",
            ),
            (
                "SubagentStart",
                "Runs on SubagentStart; adds its output to the context",
            ),
            ("Stop", "Runs on Stop; not loaded into context"),
            ("PreToolUse", "Runs on PreToolUse; not loaded into context"),
        ] {
            let shown = item_line(&hook_on(event), None);

            assert_eq!(
                shown,
                Line {
                    text: expected.into(),
                    warning: false,
                    own: false
                },
                "{event}"
            );
        }
    }

    #[test]
    fn a_connector_line_names_its_kind_and_marks_a_built_in_server() {
        let connector = |config: serde_json::Value| Item {
            config: Some(config),
            ..Item::new(
                Source::Connectors,
                ItemType::McpServer,
                "claude-in-chrome",
                "claude-in-chrome".into(),
                "claude-in-chrome".into(),
            )
        };
        let env_item = hook_on("Stop");

        let built_in = item_line(
            &env_item,
            Some(&connector(json!({
                "transport": "builtIn", "health": "connected", "status": "Enabled", "issue": null
            }))),
        );
        let hosted = item_line(
            &env_item,
            Some(&connector(json!({
                "transport": "connector", "health": "failed", "status": "Failed to connect",
                "issue": "The server answered 503"
            }))),
        );

        assert_eq!(built_in.text, "Built-in · Enabled");
        assert!(!built_in.warning);
        assert_eq!(
            hosted.text,
            "claude.ai connector · Failed to connect · The server answered 503"
        );
        assert!(hosted.warning);
    }

    #[test]
    fn two_rows_without_their_own_words_share_their_text() {
        let lines = [
            line("Loads every session", false),
            line("Loads every session", false),
        ];

        assert_eq!(shared_note(&lines), Some("Loads every session".into()));
    }

    #[test]
    fn rows_with_their_own_words_do_not_count_towards_the_shared_text() {
        let lines = [
            line("Loads every session", false),
            line("Drafts release notes", true),
            line("Loads every session", false),
        ];

        assert_eq!(shared_note(&lines), Some("Loads every session".into()));
    }

    #[test]
    fn nothing_is_shared_by_fewer_than_two_rows_or_by_different_texts() {
        let single = [line("Loads every session", false)];
        let only_own = [line("A", true), line("A", true)];
        let different = [
            line("Loads every session", false),
            line("Not loaded into context", false),
            line("Loads every session", false),
        ];

        for (lines, name) in [
            (&single[..], "one row"),
            (&only_own[..], "own words"),
            (&different[..], "different texts"),
            (&[][..], "no rows"),
        ] {
            assert_eq!(shared_note(lines), None, "{name}");
        }
    }

    #[test]
    fn a_row_says_its_reason_then_its_line_unless_the_group_note_says_it() {
        let loads = line("Loads every session", false);
        let own = line("Drafts release notes", true);

        for (reason, line, shared, expected) in [
            (None, &loads, None, "Loads every session"),
            (None, &loads, Some("Loads every session"), ""),
            (
                Some("Shadowed"),
                &loads,
                Some("Loads every session"),
                "Shadowed",
            ),
            (
                Some("Shadowed"),
                &loads,
                None,
                "Shadowed · Loads every session",
            ),
            (
                Some("Shadowed"),
                &own,
                Some("Drafts release notes"),
                "Shadowed · Drafts release notes",
            ),
            (None, &own, None, "Drafts release notes"),
            (Some(""), &loads, Some("Loads every session"), ""),
        ] {
            assert_eq!(
                row_text(reason, line, shared),
                expected,
                "{reason:?} {} {shared:?}",
                line.text
            );
        }
    }
}
