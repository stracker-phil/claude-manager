//! The cost of one item, by type: what Claude Code puts into every session and what only when the item is used.

use std::path::{Path, PathBuf};

use super::{ContentKind, Cost, estimate};
use crate::scan::{
    Import, ImportState, Item, ItemType, Source, frontmatter, memory_head, without_block_comments,
};

const MEMORY_INDEX: &str = "MEMORY.md";
const MANUAL_ONLY: &str = "disable-model-invocation";

/// What the cost of an item depends on beyond the item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CostContext {
    /// The open project: CLAUDE.md files in its subfolders load only when Claude works there.
    pub project_root: Option<PathBuf>,
}

/// The estimated cost of `item` when it loads. Whether it loads at all (shadowed, not approved, not the active
/// output style) is the environment's business.
pub fn item_cost(item: &Item, context: &CostContext) -> Cost {
    match item.item_type {
        ItemType::ClaudeMd if is_nested(item, context) => Cost::when_used(context_tokens(item)),
        ItemType::ClaudeMd => Cost::every_session(context_tokens(item)),
        ItemType::Rule if item.paths.is_empty() => Cost::every_session(context_tokens(item)),
        ItemType::Rule => Cost::when_used(context_tokens(item)),
        ItemType::MemoryNote if item.slug == MEMORY_INDEX => {
            Cost::every_session(memory_index_tokens(item))
        }
        ItemType::MemoryNote => Cost::when_used(context_tokens(item)),
        ItemType::Skill => listed(item, &item.slug, !manual_only(item)),
        ItemType::Command => {
            let described = !frontmatter::text(&item.fields, "description").is_empty();
            listed(
                item,
                &format!("/{}", item.slug),
                described && !manual_only(item),
            )
        }
        ItemType::Agent => listed(item, &item.slug, true),
        ItemType::OutputStyle => Cost::every_session(estimate(&item.body, ContentKind::Prose)),
        ItemType::McpServer => Cost::every_session(estimate(
            &format!("{}: {}", item.slug, item.description),
            ContentKind::Structured,
        )),
        ItemType::Hook | ItemType::Settings => Cost::default(),
    }
}

/// Claude Code lists at most this many characters of a skill's description.
pub const MAX_LISTED_DESCRIPTION: usize = 1_536;

/// The part of a skill's or command's `description` Claude Code lists.
pub fn listed_description(item_type: ItemType, description: &str) -> &str {
    if !matches!(item_type, ItemType::Skill | ItemType::Command) {
        return description;
    }
    match description.char_indices().nth(MAX_LISTED_DESCRIPTION) {
        Some((end, _)) => &description[..end],
        None => description,
    }
}

/// Skills, commands and agents: a line with the name and description is listed in every session (when `listed`)
/// so Claude can pick it; the body loads when it runs.
fn listed(item: &Item, name: &str, listed: bool) -> Cost {
    let listing = if listed {
        estimate(
            &format!(
                "- {name}: {}",
                listed_description(item.item_type, &item.description)
            ),
            ContentKind::Prose,
        )
    } else {
        0
    };
    Cost {
        every_session: listing,
        when_used: estimate(&item.body, ContentKind::Prose),
    }
}

fn manual_only(item: &Item) -> bool {
    frontmatter::flag(&item.fields, MANUAL_ONLY)
}

/// The text with every file it imports, as Claude Code loads it.
fn context_tokens(item: &Item) -> u32 {
    estimate(&without_block_comments(&item.body), ContentKind::Prose)
        + imports_tokens(&item.imports)
}

/// What the loaded files among `imports` add, their own imports included.
pub fn imports_tokens(imports: &[Import]) -> u32 {
    imports
        .iter()
        .filter(|import| import.state == ImportState::Loaded)
        .map(|import| {
            estimate(&without_block_comments(&import.text), ContentKind::Prose)
                + imports_tokens(&import.imports)
        })
        .sum()
}

/// Only the head of the memory index loads (`scan::memory_head`).
fn memory_index_tokens(item: &Item) -> u32 {
    let body = without_block_comments(&item.body);
    estimate(memory_head(&body).0, ContentKind::Prose) + imports_tokens(&item.imports)
}

/// A project CLAUDE.md in a subfolder (not the project's own, not `.claude/CLAUDE.md`, not a parent folder's).
fn is_nested(item: &Item, context: &CostContext) -> bool {
    let (Some(root), Some(path)) = (&context.project_root, &item.path) else {
        return false;
    };
    if item.source != Source::Project || !path.starts_with(root) {
        return false;
    }
    let folder = path.parent().unwrap_or(Path::new(""));
    folder != root && folder != root.join(".claude")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::Field;

    /// A text of `tokens` prose tokens (tokens must be a multiple of 5).
    fn prose(tokens: usize) -> String {
        "x".repeat(tokens * 18 / 5)
    }

    fn item(item_type: ItemType, slug: &str) -> Item {
        Item::new(
            Source::User,
            item_type,
            "key",
            slug.into(),
            slug.to_uppercase(),
        )
    }

    fn with_body(mut item: Item, tokens: usize) -> Item {
        item.body = prose(tokens);
        item
    }

    fn with_field(mut item: Item, key: &str, value: serde_json::Value) -> Item {
        item.fields.push(Field {
            key: key.into(),
            value,
        });
        item
    }

    fn at(mut item: Item, source: Source, path: &str) -> Item {
        item.source = source;
        item.path = Some(PathBuf::from(path));
        item
    }

    fn import(state: ImportState, tokens: usize, imports: Vec<Import>) -> Import {
        Import {
            reference: "notes.md".into(),
            path: PathBuf::from("/demo/notes.md"),
            state,
            text: prose(tokens),
            imports,
        }
    }

    fn cost(item: &Item) -> Cost {
        item_cost(item, &CostContext::default())
    }

    fn project_cost(item: &Item) -> Cost {
        item_cost(
            item,
            &CostContext {
                project_root: Some(PathBuf::from("/demo/app")),
            },
        )
    }

    #[test]
    fn a_claude_md_loads_in_every_session() {
        let item = with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 20);

        assert_eq!(cost(&item), Cost::every_session(20));
    }

    #[test]
    fn a_claude_md_counts_the_files_it_imports_nested_ones_included() {
        let mut item = with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 10);
        item.imports = vec![
            import(
                ImportState::Loaded,
                5,
                vec![import(ImportState::Loaded, 5, vec![])],
            ),
            import(ImportState::Loaded, 15, vec![]),
        ];

        assert_eq!(cost(&item), Cost::every_session(35));
    }

    #[test]
    fn imports_that_did_not_load_cost_nothing_with_everything_below_them() {
        let mut item = with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 10);
        item.imports = vec![
            import(
                ImportState::Missing,
                100,
                vec![import(ImportState::Loaded, 100, vec![])],
            ),
            import(ImportState::Unreadable, 100, vec![]),
            import(ImportState::TooDeep, 100, vec![]),
        ];

        assert_eq!(cost(&item), Cost::every_session(10));
    }

    #[test]
    fn a_project_claude_md_in_a_subfolder_loads_only_when_used() {
        let item = at(
            with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 20),
            Source::Project,
            "/demo/app/packages/api/CLAUDE.md",
        );

        assert_eq!(project_cost(&item), Cost::when_used(20));
    }

    #[test]
    fn claude_md_files_outside_a_subfolder_of_the_project_load_in_every_session() {
        for (source, path) in [
            (Source::Project, "/demo/app/CLAUDE.md"),
            (Source::Project, "/demo/app/.claude/CLAUDE.md"),
            (Source::Project, "/demo/CLAUDE.md"),
            (
                Source::ProjectLocal,
                "/demo/app/packages/api/CLAUDE.local.md",
            ),
            (Source::User, "/demo/app/packages/api/CLAUDE.md"),
        ] {
            let item = at(
                with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 20),
                source,
                path,
            );

            assert_eq!(project_cost(&item), Cost::every_session(20), "{path}");
        }
    }

    #[test]
    fn without_an_open_project_every_claude_md_loads_in_every_session() {
        let item = at(
            with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 20),
            Source::Project,
            "/demo/app/packages/api/CLAUDE.md",
        );

        assert_eq!(cost(&item), Cost::every_session(20));
    }

    #[test]
    fn a_rule_without_paths_loads_in_every_session_and_with_paths_when_used() {
        let always = with_body(item(ItemType::Rule, "style"), 10);
        let mut scoped = with_body(item(ItemType::Rule, "api"), 10);
        scoped.paths = vec!["src/api/**".into()];

        assert_eq!(cost(&always), Cost::every_session(10));
        assert_eq!(cost(&scoped), Cost::when_used(10));
    }

    #[test]
    fn a_rule_counts_its_imports() {
        let mut rule = with_body(item(ItemType::Rule, "style"), 10);
        rule.imports = vec![import(ImportState::Loaded, 5, vec![])];

        assert_eq!(cost(&rule), Cost::every_session(15));
    }

    #[test]
    fn only_the_first_200_lines_of_the_memory_index_load() {
        let mut index = item(ItemType::MemoryNote, "MEMORY.md");
        index.body = vec!["x".repeat(17); 300].join("\n");

        assert_eq!(cost(&index), Cost::every_session(1_000));
    }

    #[test]
    fn the_memory_index_also_stops_at_25_kb_at_a_line_end() {
        let mut index = item(ItemType::MemoryNote, "MEMORY.md");
        index.body = vec!["x".repeat(300); 100].join("\n");

        assert_eq!(cost(&index), Cost::every_session(7_107));
    }

    #[test]
    fn block_comments_cost_nothing_in_files_rules_the_memory_index_and_imports() {
        let comment = "<!-- note to self\nspanning lines -->\n";
        let mut claude_md = item(ItemType::ClaudeMd, "CLAUDE.md");
        claude_md.body = format!("{comment}{}", prose(20));
        let mut rule = item(ItemType::Rule, "style");
        rule.body = format!("{comment}{}", prose(10));
        let mut index = item(ItemType::MemoryNote, "MEMORY.md");
        index.body = format!("{comment}{}", prose(10));
        let mut importing = with_body(item(ItemType::ClaudeMd, "CLAUDE.md"), 10);
        let mut imported = import(ImportState::Loaded, 5, vec![]);
        imported.text = format!("<!-- hidden -->\n{}", prose(5));
        importing.imports = vec![imported];

        assert_eq!(cost(&claude_md), Cost::every_session(20));
        assert_eq!(cost(&rule), Cost::every_session(10));
        assert_eq!(cost(&index), Cost::every_session(10));
        assert_eq!(cost(&importing), Cost::every_session(15));
    }

    #[test]
    fn a_comment_inside_a_fenced_block_still_costs() {
        let mut claude_md = item(ItemType::ClaudeMd, "CLAUDE.md");
        claude_md.body = format!("```html\n<!-- shown -->\n```\n{}", prose(10));

        assert_eq!(
            cost(&claude_md),
            Cost::every_session(estimate(&claude_md.body, ContentKind::Prose))
        );
    }

    #[test]
    fn a_short_memory_index_loads_whole() {
        let index = with_body(item(ItemType::MemoryNote, "MEMORY.md"), 10);

        assert_eq!(cost(&index), Cost::every_session(10));
    }

    #[test]
    fn other_memory_notes_load_when_used() {
        let note = with_body(item(ItemType::MemoryNote, "deploy-notes.md"), 20);

        assert_eq!(cost(&note), Cost::when_used(20));
    }

    #[test]
    fn a_skill_lists_its_description_every_session_and_loads_its_body_when_used() {
        let mut skill = with_body(item(ItemType::Skill, "s"), 20);
        skill.description = "d".repeat(13);

        assert_eq!(
            cost(&skill),
            Cost {
                every_session: 5,
                when_used: 20
            }
        );
    }

    #[test]
    fn only_a_skill_or_commands_description_is_cut_in_the_listing_at_a_character() {
        let long = "d".repeat(2_000);
        let accented = "é".repeat(2_000);

        for (item_type, description, expected) in [
            (
                ItemType::Skill,
                long.as_str(),
                "d".repeat(MAX_LISTED_DESCRIPTION),
            ),
            (
                ItemType::Command,
                long.as_str(),
                "d".repeat(MAX_LISTED_DESCRIPTION),
            ),
            (
                ItemType::Skill,
                accented.as_str(),
                "é".repeat(MAX_LISTED_DESCRIPTION),
            ),
            (ItemType::Agent, long.as_str(), long.clone()),
            (ItemType::McpServer, long.as_str(), long.clone()),
            (ItemType::Skill, "Drafts notes", "Drafts notes".to_string()),
            (ItemType::Skill, "", String::new()),
        ] {
            assert_eq!(
                listed_description(item_type, description),
                expected,
                "{item_type:?} {}",
                description.len()
            );
        }
    }

    #[test]
    fn a_skill_description_over_the_limit_costs_what_the_limit_costs() {
        let described = |length: usize| {
            let mut skill = item(ItemType::Skill, "s");
            skill.description = "d".repeat(length);
            skill
        };

        assert_eq!(
            cost(&described(5_000)),
            cost(&described(MAX_LISTED_DESCRIPTION))
        );
        assert!(
            cost(&described(MAX_LISTED_DESCRIPTION)).every_session
                > cost(&described(1_000)).every_session
        );
    }

    #[test]
    fn a_skill_that_disables_model_invocation_is_not_listed() {
        for value in [json!(true), json!("true"), json!("TRUE")] {
            let mut skill = with_body(item(ItemType::Skill, "s"), 20);
            skill.description = "d".repeat(13);
            let skill = with_field(skill, "disable-model-invocation", value.clone());

            assert_eq!(cost(&skill), Cost::when_used(20), "{value}");
        }
    }

    #[test]
    fn a_skill_with_the_flag_off_is_listed() {
        let mut skill = item(ItemType::Skill, "s");
        skill.description = "d".repeat(13);
        let skill = with_field(skill, "disable-model-invocation", json!(false));

        assert_eq!(cost(&skill), Cost::every_session(5));
    }

    #[test]
    fn a_command_is_listed_only_with_a_frontmatter_description() {
        let mut command = with_body(item(ItemType::Command, "s"), 20);
        command.description = "d".repeat(12);

        assert_eq!(cost(&command), Cost::when_used(20));

        let described = with_field(command, "description", json!("Ship it"));
        assert_eq!(
            cost(&described),
            Cost {
                every_session: 5,
                when_used: 20
            }
        );
    }

    #[test]
    fn a_manual_only_command_is_not_listed_even_with_a_description() {
        let mut command = with_body(item(ItemType::Command, "s"), 20);
        command.description = "d".repeat(12);
        let command = with_field(command, "description", json!("Ship it"));
        let command = with_field(command, "disable-model-invocation", json!(true));

        assert_eq!(cost(&command), Cost::when_used(20));
    }

    #[test]
    fn an_agent_is_listed_every_session_and_loads_its_prompt_when_used() {
        let mut agent = with_body(item(ItemType::Agent, "s"), 40);
        agent.description = "d".repeat(13);

        assert_eq!(
            cost(&agent),
            Cost {
                every_session: 5,
                when_used: 40
            }
        );
    }

    #[test]
    fn an_agent_is_listed_even_when_it_disables_model_invocation() {
        let mut agent = item(ItemType::Agent, "s");
        agent.description = "d".repeat(13);
        let agent = with_field(agent, "disable-model-invocation", json!(true));

        assert_eq!(cost(&agent), Cost::every_session(5));
    }

    #[test]
    fn an_output_style_costs_its_body_in_every_session() {
        let style = with_body(item(ItemType::OutputStyle, "concise"), 20);

        assert_eq!(cost(&style), Cost::every_session(20));
    }

    #[test]
    fn an_mcp_server_costs_its_name_and_target_as_structured_text() {
        let mut server = item(ItemType::McpServer, "db");
        server.description = "d".repeat(26);

        assert_eq!(cost(&server), Cost::every_session(10));
    }

    #[test]
    fn hooks_and_settings_cost_nothing() {
        for item_type in [ItemType::Hook, ItemType::Settings] {
            let mut item = with_body(item(item_type, "x"), 100);
            item.description = "d".repeat(100);

            assert_eq!(cost(&item), Cost::default(), "{item_type:?}");
        }
    }
}
