//! An item read again from new text, as the scan would read it, without touching the disk: what a draft would
//! make of it (its fields, body, description, a rule's globs, a skill's or agent's name). Imports stay those
//! of the scanned file; they are resolved again once the change is saved.

use super::derive;
use super::files::stem;
use super::frontmatter;
use super::item::{Item, ItemType, Source};

/// `item` as it would read with `text` as its file.
pub fn reparse(item: &Item, text: &str) -> Item {
    let mut next = item.clone();
    match item.item_type {
        ItemType::ClaudeMd => next.body = text.to_string(),
        ItemType::Hook | ItemType::McpServer => {}
        ItemType::Settings => next.config = serde_json::from_str(text).ok(),
        markdown => {
            let namespace = namespace(item);
            let own = own_slug(item, namespace);
            derive::fill(
                &mut next,
                frontmatter::parse(text, markdown),
                own,
                namespace,
            );
        }
    }
    next
}

/// A plugin's items are addressed as `plugin:item`.
fn namespace(item: &Item) -> Option<&str> {
    match item.source {
        Source::Plugin { .. } => item.slug.split_once(':').map(|(namespace, _)| namespace),
        _ => None,
    }
}

/// The slug the item's place gives it: a skill's folder, an agent's file name; other types' slugs don't depend
/// on the frontmatter.
fn own_slug(item: &Item, namespace: Option<&str>) -> String {
    let path = item.path.as_deref();
    let own = match item.item_type {
        ItemType::Skill => path
            .and_then(|path| path.parent()?.file_name())
            .map(|folder| folder.to_string_lossy().into_owned()),
        ItemType::Agent => path.map(stem),
        _ => None,
    };
    match (own, namespace) {
        (Some(own), Some(namespace)) => format!("{namespace}:{own}"),
        (Some(own), None) => own,
        (None, _) => item.slug.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::scan::Field;

    fn item(item_type: ItemType, slug: &str, name: &str) -> Item {
        Item::new(Source::User, item_type, "k", slug.into(), name.into())
    }

    fn field(key: &str, value: serde_json::Value) -> Field {
        Field {
            key: key.into(),
            value,
        }
    }

    #[test]
    fn a_skills_slug_and_name_follow_its_declared_name() {
        let skill = item(ItemType::Skill, "release-notes", "Release notes");

        let next = reparse(
            &skill,
            "---\nname: weekly-digest\ndescription: Sums up the week\n---\nBody\n",
        );

        assert_eq!(next.slug, "weekly-digest");
        assert_eq!(next.name, "Weekly digest");
        assert_eq!(next.description, "Sums up the week");
        assert_eq!(next.body, "Body\n");
        assert_eq!(
            next.fields,
            vec![
                field("name", json!("weekly-digest")),
                field("description", json!("Sums up the week")),
            ]
        );
        assert_eq!(next.id, skill.id);
    }

    #[test]
    fn an_agent_takes_its_name_the_same_way() {
        let agent = item(ItemType::Agent, "code-reviewer", "Code reviewer");

        let next = reparse(&agent, "---\nname: diff-checker\n---\nBody");

        assert_eq!(next.slug, "diff-checker");
        assert_eq!(next.name, "Diff checker");
    }

    #[test]
    fn a_plugin_items_slug_keeps_its_namespace() {
        let skill = Item {
            path: Some(PathBuf::from("/w/plugin/skills/style-guide/SKILL.md")),
            ..Item::new(
                Source::Plugin {
                    id: "review-kit@example-tools".into(),
                },
                ItemType::Skill,
                "k",
                "review-kit:style-guide".into(),
                "Style guide".into(),
            )
        };

        let renamed = reparse(&skill, "---\nname: audit\n---\nBody");
        let unnamed = reparse(&renamed, "---\ndescription: D\n---\nBody");

        assert_eq!(renamed.slug, "review-kit:audit");
        assert_eq!(renamed.name, "Audit");
        assert_eq!(unnamed.slug, "review-kit:style-guide");
        assert_eq!(unnamed.name, "Style guide");
    }

    #[test]
    fn a_skill_or_agent_without_a_declared_name_goes_by_its_folder_or_file() {
        let skill = Item {
            path: Some(PathBuf::from(
                "/w/home/.claude/skills/release-notes/SKILL.md",
            )),
            ..item(ItemType::Skill, "weekly-digest", "Weekly digest")
        };
        let agent = Item {
            path: Some(PathBuf::from("/w/home/.claude/agents/code-reviewer.md")),
            ..item(ItemType::Agent, "diff-checker", "Diff checker")
        };

        let skill = reparse(&skill, "---\ndescription: D\n---\nBody");
        let agent = reparse(&agent, "Just a body");

        assert_eq!(
            (skill.slug.as_str(), skill.name.as_str()),
            ("release-notes", "Release notes")
        );
        assert_eq!(
            (agent.slug.as_str(), agent.name.as_str()),
            ("code-reviewer", "Code reviewer")
        );
    }

    #[test]
    fn an_output_style_without_a_declared_name_is_named_after_its_slug() {
        let style = item(ItemType::OutputStyle, "concise", "Terse");

        let next = reparse(&style, "---\ndescription: D\n---\nx");

        assert_eq!(next.name, "Concise");
    }

    #[test]
    fn a_skill_without_a_declared_name_keeps_its_slug_and_name() {
        for text in [
            "---\ndescription: D\n---\nBody",
            "Just text",
            "---\nname: \n---\nB",
        ] {
            let skill = item(ItemType::Skill, "release-notes", "Release notes");

            let next = reparse(&skill, text);

            assert_eq!(next.slug, "release-notes", "{text:?}");
            assert_eq!(next.name, "Release notes", "{text:?}");
        }
    }

    #[test]
    fn a_rule_takes_its_globs_from_paths_and_its_description_from_the_body() {
        let rule = item(ItemType::Rule, "typescript.md", "Typescript");

        let next = reparse(
            &rule,
            "---\npaths:\n  - src/**\n  - \"docs/**\"\ndescription: Not used\n---\n\n# Typescript style\nMore\n",
        );

        assert_eq!(next.paths, ["src/**", "docs/**"]);
        assert_eq!(next.description, "Typescript style");
        assert_eq!(next.body, "\n# Typescript style\nMore\n");
        assert_eq!(reparse(&rule, "Plain rule\n").paths, Vec::<String>::new());
    }

    #[test]
    fn a_command_describes_itself_by_its_first_line_unless_it_has_a_description() {
        let command = item(ItemType::Command, "standup", "Standup");

        assert_eq!(
            reparse(
                &command,
                "---\nmodel: haiku\n---\n# Daily standup\nAsk three things.\n"
            )
            .description,
            "Daily standup"
        );
        assert_eq!(
            reparse(
                &command,
                "---\ndescription: Prepares the standup\n---\n# Heading\n"
            )
            .description,
            "Prepares the standup"
        );
    }

    #[test]
    fn output_styles_and_memory_notes_take_a_declared_name_but_the_index_keeps_its_own() {
        for (item_type, slug, name, text, expected) in [
            (
                ItemType::OutputStyle,
                "concise",
                "Concise",
                "---\nname: Terse\n---\nx",
                "Terse",
            ),
            (
                ItemType::OutputStyle,
                "concise",
                "Concise",
                "---\ndescription: D\n---\nx",
                "Concise",
            ),
            (
                ItemType::MemoryNote,
                "deploy.md",
                "Deploy",
                "---\nname: Deploy checklist\n---\nx",
                "Deploy checklist",
            ),
            (
                ItemType::MemoryNote,
                "MEMORY.md",
                "Memory index",
                "---\nname: Other\n---\nx",
                "Memory index",
            ),
        ] {
            let note = item(item_type, slug, name);

            assert_eq!(reparse(&note, text).name, expected, "{slug}");
        }
    }

    #[test]
    fn a_claude_md_reads_as_its_whole_text() {
        let claude_md = item(ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md");

        let next = reparse(&claude_md, "---\nnot: frontmatter\n---\n# Title\n");

        assert_eq!(next.body, "---\nnot: frontmatter\n---\n# Title\n");
        assert_eq!(next.fields, Vec::<Field>::new());
    }

    #[test]
    fn a_settings_file_reads_as_its_json_or_as_nothing_when_it_is_not_json() {
        let settings = item(ItemType::Settings, "settings.json", "settings.json");

        assert_eq!(
            reparse(&settings, "{ \"model\": \"opus\" }").config,
            Some(json!({ "model": "opus" }))
        );
        assert_eq!(reparse(&settings, "{ \"model\": ").config, None);
    }

    #[test]
    fn entries_of_a_json_file_read_as_they_were() {
        for item_type in [ItemType::Hook, ItemType::McpServer] {
            let entry = Item {
                config: Some(json!({ "command": "node" })),
                ..item(item_type, "entry", "Entry")
            };

            assert_eq!(reparse(&entry, "anything"), entry, "{item_type:?}");
        }
    }

    #[test]
    fn broken_frontmatter_reads_as_no_fields() {
        let skill = item(ItemType::Skill, "release-notes", "Release notes");

        let next = reparse(&skill, "---\nname: [unclosed\n---\nBody");

        assert_eq!(next.fields, Vec::<Field>::new());
        assert_eq!(next.description, "");
        assert_eq!(next.slug, "release-notes");
    }
}
