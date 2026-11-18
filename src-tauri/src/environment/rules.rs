//! Claude Code's rules for which item loads: settings precedence, approval of the project's MCP servers, the
//! active output style, and shadowing between same-named items of different sources.

use serde_json::{Map, Value};

use super::ItemState;
use crate::scan::{Item, ItemType, Source};

/// Settings files in rising precedence: user < project < project (only you) < managed.
fn settings_rank(source: &Source) -> Option<u8> {
    match source {
        Source::User => Some(0),
        Source::Project => Some(1),
        Source::ProjectLocal => Some(2),
        Source::Managed => Some(3),
        _ => None,
    }
}

/// The settings files in rising precedence (later files win), with their content.
fn settings_in_order(items: &[Item]) -> Vec<&Map<String, Value>> {
    let mut files: Vec<(u8, &Map<String, Value>)> = items
        .iter()
        .filter(|item| item.item_type == ItemType::Settings)
        .filter_map(|item| {
            let rank = settings_rank(&item.source)?;
            Some((rank, item.config.as_ref()?.as_object()?))
        })
        .collect();
    files.sort_by_key(|(rank, _)| *rank);
    files.into_iter().map(|(_, settings)| settings).collect()
}

/// The value of setting `key` that wins, as text; blank values don't count.
pub fn setting_text(items: &[Item], key: &str) -> Option<String> {
    settings_in_order(items)
        .into_iter()
        .rev()
        .find_map(|settings| {
            settings
                .get(key)?
                .as_str()
                .map(str::trim)
                .filter(|v| !v.is_empty())
        })
        .map(String::from)
}

/// The number the winning settings file gives `key`.
pub fn setting_number(items: &[Item], key: &str) -> Option<f64> {
    settings_in_order(items)
        .into_iter()
        .rev()
        .find_map(|settings| settings.get(key)?.as_f64())
}

/// Each item's state and the id of the item that shadows it, in item order.
pub fn states(
    items: &[Item],
    output_style: Option<&str>,
    project_state: Option<&Map<String, Value>>,
) -> Vec<(ItemState, Option<String>)> {
    let approval = Approval::new(items, project_state);
    let mut states: Vec<(ItemState, Option<String>)> = items
        .iter()
        .map(|item| (own_state(item, output_style, &approval), None))
        .collect();
    shadow(items, &mut states);
    states
}

/// What the item itself decides, before other items are compared.
fn own_state(item: &Item, output_style: Option<&str>, approval: &Approval) -> ItemState {
    match item.item_type {
        ItemType::McpServer if item.source == Source::Project && !approval.approves(&item.slug) => {
            ItemState::NeedsApproval
        }
        ItemType::OutputStyle if !is_style(item, output_style) => ItemState::InactiveStyle,
        _ => ItemState::Active,
    }
}

fn is_style(item: &Item, output_style: Option<&str>) -> bool {
    output_style.is_some_and(|style| {
        item.slug.eq_ignore_ascii_case(style) || item.name.eq_ignore_ascii_case(style)
    })
}

/// Which servers of the project's `.mcp.json` Claude Code starts: the ones approved in any settings file or in
/// `.claude.json` for the project, or all of them with `enableAllProjectMcpServers`.
struct Approval {
    all: bool,
    names: Vec<String>,
}

const ENABLE_ALL: &str = "enableAllProjectMcpServers";
const ENABLED: &str = "enabledMcpjsonServers";

impl Approval {
    fn new(items: &[Item], project_state: Option<&Map<String, Value>>) -> Self {
        let sources: Vec<&Map<String, Value>> = settings_in_order(items)
            .into_iter()
            .chain(project_state)
            .collect();
        Self {
            all: sources
                .iter()
                .any(|settings| settings.get(ENABLE_ALL).and_then(Value::as_bool) == Some(true)),
            names: sources
                .iter()
                .filter_map(|settings| settings.get(ENABLED)?.as_array())
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect(),
        }
    }

    fn approves(&self, server: &str) -> bool {
        self.all || self.names.iter().any(|name| name == server)
    }
}

/// Items that compete for one name, and how each source ranks among them (lower wins). Plugin items are named
/// `plugin:item` and never collide; CLAUDE.md files, rules, hooks and settings all load side by side.
fn competition(item: &Item) -> Option<(&'static str, u8)> {
    let source = &item.source;
    let (group, rank) = match item.item_type {
        // Claude Code merges commands into skills; a skill wins over a command of the same name.
        ItemType::Skill | ItemType::Command => ("skill", skill_rank(source)),
        ItemType::Agent => ("agent", project_before_user_rank(source)),
        ItemType::OutputStyle => ("output-style", project_before_user_rank(source)),
        ItemType::McpServer => ("mcp-server", mcp_server_rank(source)),
        ItemType::ClaudeMd
        | ItemType::Rule
        | ItemType::Hook
        | ItemType::Settings
        | ItemType::MemoryNote => return None,
    };
    Some((group, rank?))
}

fn skill_rank(source: &Source) -> Option<u8> {
    match source {
        Source::Managed => Some(0),
        Source::User => Some(1),
        Source::Project => Some(2),
        Source::Synced => Some(3),
        _ => None,
    }
}

fn project_before_user_rank(source: &Source) -> Option<u8> {
    match source {
        Source::Managed => Some(0),
        Source::Project => Some(1),
        Source::User => Some(2),
        _ => None,
    }
}

fn mcp_server_rank(source: &Source) -> Option<u8> {
    match source {
        Source::Managed => Some(0),
        Source::ProjectLocal => Some(1),
        Source::Project => Some(2),
        Source::User => Some(3),
        _ => None,
    }
}

/// A skill before a command of the same source.
fn type_order(item: &Item) -> u8 {
    u8::from(item.item_type == ItemType::Command)
}

/// An active item that competes for a name.
struct Contender {
    index: usize,
    /// The group and the lowercased name.
    key: (&'static str, String),
    /// Source rank, then a skill before a command; lower wins.
    order: (u8, u8),
}

/// Marks every active item that loses to an active same-named item of a stronger source.
fn shadow(items: &[Item], states: &mut [(ItemState, Option<String>)]) {
    let mut contenders: Vec<Contender> = items
        .iter()
        .enumerate()
        .filter(|(index, _)| states[*index].0 == ItemState::Active)
        .filter_map(|(index, item)| {
            let (group, rank) = competition(item)?;
            Some(Contender {
                index,
                key: (group, item.slug.to_lowercase()),
                order: (rank, type_order(item)),
            })
        })
        .collect();
    // A stable sort keeps item order within a key, and `min_by_key` returns the first of equal minimums, so the
    // first of equally strong items wins.
    contenders.sort_by(|a, b| a.key.cmp(&b.key));
    for rivals in contenders.chunk_by(|a, b| a.key == b.key) {
        let Some(winner) = rivals.iter().min_by_key(|c| c.order) else {
            continue;
        };
        for loser in rivals.iter().filter(|c| c.index != winner.index) {
            states[loser.index] = (ItemState::Shadowed, Some(items[winner.index].id.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn item(source: Source, item_type: ItemType, slug: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), slug.into())
    }

    fn plugin(id: &str) -> Source {
        Source::Plugin { id: id.into() }
    }

    fn settings(source: Source, content: Value) -> Item {
        Item {
            config: Some(content),
            ..item(source, ItemType::Settings, "settings.json")
        }
    }

    fn state_map(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    fn only_states(items: &[Item]) -> Vec<ItemState> {
        states(items, None, None)
            .into_iter()
            .map(|(state, _)| state)
            .collect()
    }

    fn shadowed_by(id: &str) -> (ItemState, Option<String>) {
        (ItemState::Shadowed, Some(id.to_string()))
    }

    const ACTIVE: (ItemState, Option<String>) = (ItemState::Active, None);

    #[test]
    fn a_user_skill_beats_a_project_and_a_synced_skill_of_the_same_name() {
        let items = [
            item(Source::Project, ItemType::Skill, "deploy"),
            item(Source::Synced, ItemType::Skill, "deploy"),
            item(Source::User, ItemType::Skill, "deploy"),
        ];

        assert_eq!(
            states(&items, None, None),
            [
                shadowed_by("user/skill/deploy"),
                shadowed_by("user/skill/deploy"),
                ACTIVE
            ]
        );
    }

    #[test]
    fn a_managed_skill_beats_every_other_source() {
        let items = [
            item(Source::User, ItemType::Skill, "deploy"),
            item(Source::Managed, ItemType::Skill, "deploy"),
            item(Source::Project, ItemType::Skill, "deploy"),
        ];

        assert_eq!(
            states(&items, None, None),
            [
                shadowed_by("managed/skill/deploy"),
                ACTIVE,
                shadowed_by("managed/skill/deploy")
            ]
        );
    }

    #[test]
    fn a_project_agent_beats_a_user_agent_of_the_same_name() {
        let items = [
            item(Source::User, ItemType::Agent, "reviewer"),
            item(Source::Project, ItemType::Agent, "reviewer"),
        ];

        assert_eq!(
            states(&items, None, None),
            [shadowed_by("project/agent/reviewer"), ACTIVE]
        );
    }

    #[test]
    fn a_project_output_style_beats_a_user_one_when_the_style_is_chosen() {
        let items = [
            item(Source::User, ItemType::OutputStyle, "concise"),
            item(Source::Project, ItemType::OutputStyle, "concise"),
        ];

        assert_eq!(
            states(&items, Some("concise"), None),
            [shadowed_by("project/output-style/concise"), ACTIVE]
        );
    }

    #[test]
    fn mcp_servers_rank_managed_then_local_then_project_then_user() {
        let items = [
            item(Source::User, ItemType::McpServer, "db"),
            item(Source::Project, ItemType::McpServer, "db"),
            item(Source::ProjectLocal, ItemType::McpServer, "db"),
        ];
        let approved = state_map(json!({ "enableAllProjectMcpServers": true }));

        assert_eq!(
            states(&items, None, Some(&approved)),
            [
                shadowed_by("project-local/mcp-server/db"),
                shadowed_by("project-local/mcp-server/db"),
                ACTIVE
            ]
        );

        let with_managed = [
            items[2].clone(),
            item(Source::Managed, ItemType::McpServer, "db"),
        ];
        assert_eq!(
            states(&with_managed, None, None),
            [shadowed_by("managed/mcp-server/db"), ACTIVE]
        );
    }

    #[test]
    fn a_skill_beats_a_command_of_the_same_name_and_source() {
        let items = [
            item(Source::User, ItemType::Command, "ship"),
            item(Source::User, ItemType::Skill, "ship"),
        ];

        assert_eq!(
            states(&items, None, None),
            [shadowed_by("user/skill/ship"), ACTIVE]
        );
    }

    #[test]
    fn a_command_of_a_stronger_source_beats_a_skill_of_a_weaker_one() {
        let items = [
            item(Source::User, ItemType::Command, "ship"),
            item(Source::Project, ItemType::Skill, "ship"),
        ];

        assert_eq!(
            states(&items, None, None),
            [ACTIVE, shadowed_by("user/command/ship")]
        );
    }

    #[test]
    fn names_are_compared_ignoring_case() {
        let items = [
            item(Source::Project, ItemType::Skill, "deploy"),
            item(Source::User, ItemType::Skill, "Deploy"),
        ];

        assert_eq!(
            states(&items, None, None),
            [shadowed_by("user/skill/Deploy"), ACTIVE]
        );
    }

    #[test]
    fn plugin_items_never_collide_with_other_items_or_each_other() {
        let items = [
            item(plugin("kit@tools"), ItemType::Skill, "kit:check"),
            item(plugin("kit-two@tools"), ItemType::Skill, "kit:check"),
            item(Source::User, ItemType::Skill, "kit:check"),
            item(plugin("kit@tools"), ItemType::Agent, "kit:check"),
        ];

        assert_eq!(
            only_states(&items),
            [
                ItemState::Active,
                ItemState::Active,
                ItemState::Active,
                ItemState::Active
            ]
        );
    }

    #[test]
    fn same_named_items_of_different_kinds_load_side_by_side() {
        let items = [
            item(Source::User, ItemType::Skill, "review"),
            item(Source::Project, ItemType::Agent, "review"),
            item(Source::User, ItemType::McpServer, "review"),
            item(Source::User, ItemType::Rule, "review"),
            item(Source::Project, ItemType::Rule, "review"),
        ];

        assert_eq!(only_states(&items), [ItemState::Active; 5]);
    }

    #[test]
    fn a_server_waiting_for_approval_does_not_shadow_the_user_server_it_would_beat() {
        let items = [
            item(Source::Project, ItemType::McpServer, "db"),
            item(Source::User, ItemType::McpServer, "db"),
        ];

        assert_eq!(
            states(&items, None, None),
            [(ItemState::NeedsApproval, None), ACTIVE]
        );
    }

    #[test]
    fn an_approved_project_server_shadows_the_user_server() {
        let items = [
            item(Source::Project, ItemType::McpServer, "db"),
            item(Source::User, ItemType::McpServer, "db"),
        ];
        let approved = state_map(json!({ "enabledMcpjsonServers": ["db"] }));

        assert_eq!(
            states(&items, None, Some(&approved)),
            [ACTIVE, shadowed_by("project/mcp-server/db")]
        );
    }

    #[test]
    fn the_first_of_equally_strong_items_wins() {
        let items = [
            item(Source::Project, ItemType::McpServer, "db"),
            Item {
                id: "project/mcp-server/db-second".into(),
                ..item(Source::Project, ItemType::McpServer, "DB")
            },
        ];
        let approved = state_map(json!({ "enableAllProjectMcpServers": true }));

        assert_eq!(
            states(&items, None, Some(&approved)),
            [ACTIVE, shadowed_by("project/mcp-server/db")]
        );
    }

    #[test]
    fn the_strongest_settings_file_decides_a_setting() {
        let user = settings(Source::User, json!({ "model": "opus" }));
        let project = settings(Source::Project, json!({ "model": "sonnet" }));
        let local = settings(Source::ProjectLocal, json!({ "model": "haiku" }));
        let managed = settings(Source::Managed, json!({ "model": "sonnet[1m]" }));

        for (files, expected) in [
            (vec![&user], Some("opus")),
            (vec![&user, &project], Some("sonnet")),
            (vec![&user, &project, &local], Some("haiku")),
            (vec![&managed, &local, &project, &user], Some("sonnet[1m]")),
            (vec![&local, &user], Some("haiku")),
            (vec![], None),
        ] {
            let items: Vec<Item> = files.into_iter().cloned().collect();
            assert_eq!(
                setting_text(&items, "model").as_deref(),
                expected,
                "{} files",
                items.len()
            );
        }
    }

    #[test]
    fn blank_and_non_text_values_are_skipped_and_the_next_file_decides() {
        for (stronger, label) in [
            (json!({ "model": "" }), "empty"),
            (json!({ "model": "   " }), "blank"),
            (json!({ "model": 5 }), "number"),
            (json!({ "model": null }), "null"),
            (json!({}), "missing"),
        ] {
            let items = [
                settings(Source::User, json!({ "model": "opus" })),
                settings(Source::ProjectLocal, stronger),
            ];

            assert_eq!(
                setting_text(&items, "model").as_deref(),
                Some("opus"),
                "{label}"
            );
        }
    }

    #[test]
    fn a_number_setting_comes_from_the_winning_settings_file() {
        let user = settings(Source::User, json!({ "cleanupPeriodDays": 30 }));
        let project = settings(Source::Project, json!({ "cleanupPeriodDays": 90 }));
        let local = settings(Source::ProjectLocal, json!({ "cleanupPeriodDays": 7.5 }));

        for (files, expected) in [
            (vec![&user], Some(30.0)),
            (vec![&user, &project], Some(90.0)),
            (vec![&project, &local, &user], Some(7.5)),
            (vec![], None),
        ] {
            let items: Vec<Item> = files.into_iter().cloned().collect();
            assert_eq!(
                setting_number(&items, "cleanupPeriodDays"),
                expected,
                "{} files",
                items.len()
            );
        }
    }

    #[test]
    fn a_setting_that_is_no_number_leaves_the_decision_to_the_next_file() {
        for (stronger, label) in [
            (json!({ "cleanupPeriodDays": "90" }), "text"),
            (json!({ "cleanupPeriodDays": null }), "null"),
            (json!({}), "missing"),
        ] {
            let items = [
                settings(Source::User, json!({ "cleanupPeriodDays": 30 })),
                settings(Source::ProjectLocal, stronger),
            ];

            assert_eq!(
                setting_number(&items, "cleanupPeriodDays"),
                Some(30.0),
                "{label}"
            );
        }
    }

    #[test]
    fn a_setting_value_is_trimmed() {
        let items = [settings(
            Source::User,
            json!({ "outputStyle": "  Concise \n" }),
        )];

        assert_eq!(
            setting_text(&items, "outputStyle").as_deref(),
            Some("Concise")
        );
    }

    #[test]
    fn only_settings_files_of_known_sources_count() {
        let items = [
            settings(plugin("kit@tools"), json!({ "model": "haiku" })),
            settings(Source::Synced, json!({ "model": "haiku" })),
            Item {
                config: Some(json!({ "model": "haiku" })),
                ..item(Source::Managed, ItemType::Hook, "hook")
            },
        ];

        assert_eq!(setting_text(&items, "model"), None);
    }

    #[test]
    fn a_project_server_needs_approval_until_a_settings_file_or_claude_json_approves_it() {
        let server = [item(Source::Project, ItemType::McpServer, "db")];
        let no_state: Option<Map<String, Value>> = None;
        let cases = [
            (
                "nothing",
                vec![],
                no_state.clone(),
                ItemState::NeedsApproval,
            ),
            (
                "listed in user settings",
                vec![settings(
                    Source::User,
                    json!({ "enabledMcpjsonServers": ["db"] }),
                )],
                no_state.clone(),
                ItemState::Active,
            ),
            (
                "listed in project settings",
                vec![settings(
                    Source::Project,
                    json!({ "enabledMcpjsonServers": ["other", "db"] }),
                )],
                no_state.clone(),
                ItemState::Active,
            ),
            (
                "another server listed",
                vec![settings(
                    Source::User,
                    json!({ "enabledMcpjsonServers": ["other"] }),
                )],
                no_state.clone(),
                ItemState::NeedsApproval,
            ),
            (
                "all enabled in local settings",
                vec![settings(
                    Source::ProjectLocal,
                    json!({ "enableAllProjectMcpServers": true }),
                )],
                no_state.clone(),
                ItemState::Active,
            ),
            (
                "all explicitly off",
                vec![settings(
                    Source::User,
                    json!({ "enableAllProjectMcpServers": false }),
                )],
                no_state.clone(),
                ItemState::NeedsApproval,
            ),
            (
                "listed in claude.json",
                vec![],
                Some(state_map(json!({ "enabledMcpjsonServers": ["db"] }))),
                ItemState::Active,
            ),
            (
                "all enabled in claude.json",
                vec![],
                Some(state_map(json!({ "enableAllProjectMcpServers": true }))),
                ItemState::Active,
            ),
            (
                "claude.json without approvals",
                vec![],
                Some(state_map(json!({ "allowedTools": [] }))),
                ItemState::NeedsApproval,
            ),
        ];
        for (label, settings_files, project_state, expected) in cases {
            let items: Vec<Item> = server.iter().cloned().chain(settings_files).collect();

            assert_eq!(
                states(&items, None, project_state.as_ref())[0].0,
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn only_project_servers_need_approval() {
        let items = [
            item(Source::User, ItemType::McpServer, "a"),
            item(Source::ProjectLocal, ItemType::McpServer, "b"),
            item(Source::Managed, ItemType::McpServer, "c"),
            item(plugin("kit@tools"), ItemType::McpServer, "d"),
            item(Source::Connectors, ItemType::McpServer, "e"),
        ];

        assert_eq!(only_states(&items), [ItemState::Active; 5]);
    }

    #[test]
    fn the_chosen_output_style_is_matched_by_slug_or_name_ignoring_case() {
        let styled = Item {
            name: "Concise Answers".into(),
            ..item(Source::User, ItemType::OutputStyle, "concise")
        };
        for (chosen, expected) in [
            ("concise", ItemState::Active),
            ("CONCISE", ItemState::Active),
            ("concise answers", ItemState::Active),
            ("Verbose", ItemState::InactiveStyle),
        ] {
            assert_eq!(
                states(std::slice::from_ref(&styled), Some(chosen), None)[0].0,
                expected,
                "{chosen}"
            );
        }
    }

    #[test]
    fn without_an_output_style_setting_every_style_is_inactive() {
        let items = [
            item(Source::User, ItemType::OutputStyle, "concise"),
            item(plugin("kit@tools"), ItemType::OutputStyle, "kit:plain"),
        ];

        assert_eq!(only_states(&items), [ItemState::InactiveStyle; 2]);
    }
}
