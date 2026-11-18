//! The glossary: short explanations of the app's terms, shown as tooltips on the labels that use them (ADR 0029:
//! a tooltip on the term, not a "?" button). Keys are what the page looks the terms up by: a plain term
//! (`every-session`), a source group (`source:user`, every plugin as `source:plugin`) or a property
//! (`property:paths`).

use serde::Serialize;
use ts_rs::TS;

/// A term and what it means.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct GlossaryEntry {
    pub key: &'static str,
    /// The word as labels show it.
    pub term: &'static str,
    pub text: &'static str,
}

const fn entry(key: &'static str, term: &'static str, text: &'static str) -> GlossaryEntry {
    GlossaryEntry { key, term, text }
}

/// Every term, in the order the docs explain them.
pub const GLOSSARY: &[GlossaryEntry] = &[
    entry(
        "environment",
        "Environment",
        "A profile plus an optional project, with the plugins they enable and your organization's managed \
         settings: everything one Claude Code session can load.",
    ),
    entry(
        "sessions",
        "Sessions",
        "Preview first: what a new session starts with. Then the project's past sessions from Claude Code's logs, \
         to read and resume; while one is selected, the context panel shows what it ran with.",
    ),
    entry(
        "session-preview",
        "Session preview",
        "What a new session starts with, in the order Claude Code loads it. Switching a source off here only \
         previews the cost; nothing is changed on disk.",
    ),
    entry(
        "every-session",
        "Every session",
        "Tokens Claude Code loads at the start of every session, before you type anything. It is paid in every \
         conversation, so keep it small.",
    ),
    entry(
        "when-used",
        "When used",
        "Tokens added only when Claude uses the item, such as a skill's full instructions once it is invoked. \
         Until then only its short listing counts.",
    ),
    entry(
        "estimate",
        "Estimate",
        "Token counts are estimated from the length of the text, so they can be a little off. Claude Manager \
         never sends anything anywhere to count them.",
    ),
    entry(
        "core",
        "Claude Code core",
        "Claude Code's own system prompt and built-in tools. It is the same in every environment; you can tune \
         the number in Settings.",
    ),
    entry(
        "context-used",
        "Before you type",
        "How much of the context window is already taken when a new session starts. The rest is left for your \
         conversation and Claude's work.",
    ),
    entry(
        "context-window",
        "Context window",
        "The most text a model can consider at once, in tokens. What a new session starts with takes part of \
         it; the rest is left for the conversation.",
    ),
    entry(
        "model",
        "Model",
        "The model the settings choose (the `model` setting that wins). Without one, Claude Code uses its \
         default.",
    ),
    entry(
        "shadowed",
        "Shadowed",
        "Another source defines an item with the same name and wins, so this one doesn't load.",
    ),
    entry(
        "needs-approval",
        "Needs approval",
        "An MCP server from the project's .mcp.json that loads only after you approve it in Claude Code.",
    ),
    entry(
        "import",
        "Import",
        "An @path line in a CLAUDE.md file, rule or memory note. The imported file loads together with it.",
    ),
    entry(
        "property:paths",
        "Applies to",
        "The rule's paths globs: it loads only when Claude reads a matching file. A rule without them loads \
         every session.",
    ),
    entry(
        "source:managed",
        "Managed",
        "Set by your organization on this Mac. It wins over every other source and is read-only.",
    ),
    entry(
        "source:synced",
        "Synced",
        "Skills and plugins from your claude.ai account, including ones your organization shares. Read-only \
         here.",
    ),
    entry(
        "source:user",
        "User",
        "The profile's own files, used in every project.",
    ),
    entry(
        "source:project",
        "Project",
        "The project's CLAUDE.md and .claude folder, shared with everyone who works in it.",
    ),
    entry(
        "source:project-local",
        "Project (Only You)",
        "CLAUDE.local.md and .claude/settings.local.json: your own additions to the project, not shared.",
    ),
    entry(
        "source:memory",
        "Memory",
        "Notes Claude Code keeps for this project in the profile. The index loads every session, the notes \
         when used.",
    ),
    entry(
        "source:plugin",
        "Plugin",
        "A package of skills, agents, commands, hooks and MCP servers, enabled in the settings. Read-only here.",
    ),
    entry(
        "source:connectors",
        "Connectors",
        "MCP servers as claude mcp list reports them, including claude.ai connectors.",
    ),
    entry(
        "output-style",
        "Output style",
        "Replaces part of Claude Code's system prompt to change how it answers. Only the style the settings \
         choose loads.",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Source;
    use std::collections::HashSet;

    fn sources() -> Vec<Source> {
        vec![
            Source::Managed,
            Source::Synced,
            Source::User,
            Source::Project,
            Source::ProjectLocal,
            Source::Memory,
            Source::Plugin {
                id: "review-kit@example-tools".into(),
            },
            Source::Connectors,
        ]
    }

    fn find(key: &str) -> Option<&'static GlossaryEntry> {
        GLOSSARY.iter().find(|entry| entry.key == key)
    }

    #[test]
    fn every_key_is_unique() {
        let keys: HashSet<&str> = GLOSSARY.iter().map(|entry| entry.key).collect();
        assert_eq!(keys.len(), GLOSSARY.len());
    }

    #[test]
    fn every_entry_has_a_term_and_a_text() {
        for entry in GLOSSARY {
            assert!(!entry.term.trim().is_empty(), "{}", entry.key);
            assert!(!entry.text.trim().is_empty(), "{}", entry.key);
        }
    }

    #[test]
    fn every_source_has_an_entry_named_like_its_label() {
        for source in sources() {
            let kind = source.key();
            let kind = kind.split(':').next().unwrap();
            let key = format!("source:{kind}");
            let entry = find(&key).unwrap_or_else(|| panic!("no entry for {key}"));
            let label = match source {
                Source::Plugin { .. } => "Plugin".to_string(),
                other => other.label(),
            };
            assert_eq!(entry.term, label, "{key}");
        }
    }

    #[test]
    fn the_donut_centers_caption_is_explained_as_the_share_taken_before_you_type() {
        let entry = find("context-used").expect("context-used is explained");

        assert_eq!(entry.term, "Before you type");
        assert_eq!(
            entry.text,
            "How much of the context window is already taken when a new session starts. The rest is left for \
             your conversation and Claude's work."
        );
    }

    #[test]
    fn the_sessions_page_is_explained_before_the_session_preview() {
        let position = |key: &str| GLOSSARY.iter().position(|entry| entry.key == key).unwrap();

        assert_eq!(find("sessions").map(|entry| entry.term), Some("Sessions"));
        assert_eq!(position("sessions") + 1, position("session-preview"));
    }

    #[test]
    fn the_paths_property_is_explained() {
        assert_eq!(
            find("property:paths").map(|entry| entry.term),
            Some("Applies to")
        );
    }

    #[test]
    fn entries_serialize_with_camel_case_fields() {
        assert_eq!(
            serde_json::to_value(entry("a", "A", "About a.")).unwrap(),
            serde_json::json!({ "key": "a", "term": "A", "text": "About a." })
        );
    }
}
