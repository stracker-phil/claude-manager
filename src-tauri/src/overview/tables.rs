//! The overview's By source and By type tables: each sidebar group with its items and what they add every session
//! and when used, a row that selects the group.

use serde::Serialize;
use ts_rs::TS;

use crate::cost;
use crate::environment::Environment;
use crate::list::{GroupTally, Icon, group_tallies};
use crate::store::ui::SidebarMode;

/// A cell without a figure: the core's items and when-used, the tokens of groups that don't reach the context.
const NO_FIGURE: &str = "—";
const CORE_LABEL: &str = "Claude Code core";

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct CostRow {
    pub label: String,
    /// None for the core.
    pub icon: Option<Icon>,
    /// The sidebar group a click selects; `key` is None for the core.
    pub mode: SidebarMode,
    pub key: Option<String>,
    /// `12`, `—` for the core.
    pub items: String,
    /// `1.2k`, `—` for groups of only hooks and settings files.
    pub every_session: String,
    pub when_used: String,
    /// A plugin that is turned off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub dimmed: bool,
}

/// Claude Code's core first, then every source in sidebar order.
pub fn by_source(environment: &Environment) -> Vec<CostRow> {
    let core = CostRow {
        label: CORE_LABEL.into(),
        icon: None,
        mode: SidebarMode::Sources,
        key: None,
        items: NO_FIGURE.into(),
        every_session: cost::compact(environment.totals.core),
        when_used: NO_FIGURE.into(),
        dimmed: false,
    };
    std::iter::once(core)
        .chain(rows(environment, SidebarMode::Sources))
        .collect()
}

/// Every type the environment has, in type order.
pub fn by_type(environment: &Environment) -> Vec<CostRow> {
    rows(environment, SidebarMode::Types).collect()
}

fn rows(environment: &Environment, mode: SidebarMode) -> impl Iterator<Item = CostRow> {
    group_tallies(environment, mode)
        .into_iter()
        .map(move |tally| row(tally, mode))
}

fn row(tally: GroupTally, mode: SidebarMode) -> CostRow {
    let figure = |tokens: u32| {
        if tally.reaches_context {
            cost::compact(tokens)
        } else {
            NO_FIGURE.into()
        }
    };
    CostRow {
        every_session: figure(tally.every_session),
        when_used: figure(tally.when_used),
        label: tally.label,
        icon: Some(tally.icon),
        mode,
        key: Some(tally.key),
        items: tally.count.to_string(),
        dimmed: tally.dimmed,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::Cost;
    use crate::environment::{EnvItem, ItemState, ProfileInfo};
    use crate::scan::{Item, ItemType, Source};

    type Spec = (Item, Cost, ItemState);

    fn spec(
        source: Source,
        item_type: ItemType,
        slug: &str,
        every_session: u32,
        when_used: u32,
        state: ItemState,
    ) -> Spec {
        (
            Item::new(source, item_type, slug, slug.into(), slug.into()),
            Cost {
                every_session,
                when_used,
            },
            state,
        )
    }

    fn environment(specs: Vec<Spec>, core: u32) -> Environment {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items: specs
                .iter()
                .map(|(item, cost, state)| EnvItem::new(item, *cost, *state, None))
                .collect(),
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), core),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &cost::Budget::from(core)),
        }
    }

    fn plugin() -> Source {
        Source::Plugin {
            id: "review-kit@example-tools".into(),
        }
    }

    fn sample() -> Environment {
        environment(
            vec![
                spec(
                    Source::User,
                    ItemType::Rule,
                    "style",
                    1_200,
                    0,
                    ItemState::Active,
                ),
                spec(
                    Source::User,
                    ItemType::Skill,
                    "release-notes",
                    50,
                    400,
                    ItemState::Active,
                ),
                spec(
                    Source::User,
                    ItemType::Skill,
                    "retired",
                    9_000,
                    9_000,
                    ItemState::Shadowed,
                ),
                spec(
                    Source::Managed,
                    ItemType::Hook,
                    "Stop",
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    Source::Managed,
                    ItemType::Settings,
                    "settings.json",
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    plugin(),
                    ItemType::Agent,
                    "review-kit:auditor",
                    25,
                    600,
                    ItemState::PluginDisabled,
                ),
            ],
            16_000,
        )
    }

    fn cells(rows: &[CostRow]) -> Vec<(&str, &str, &str, &str)> {
        rows.iter()
            .map(|row| {
                (
                    row.label.as_str(),
                    row.items.as_str(),
                    row.every_session.as_str(),
                    row.when_used.as_str(),
                )
            })
            .collect()
    }

    #[test]
    fn the_source_table_starts_with_the_core_share_and_no_group_to_select() {
        let rows = by_source(&sample());

        assert_eq!(
            rows[0],
            CostRow {
                label: "Claude Code core".into(),
                icon: None,
                mode: SidebarMode::Sources,
                key: None,
                items: "—".into(),
                every_session: cost::compact(16_000),
                when_used: "—".into(),
                dimmed: false,
            }
        );
    }

    #[test]
    fn the_source_table_lists_the_sources_in_sidebar_order_with_counts_and_costs() {
        let rows = by_source(&sample());

        assert_eq!(
            cells(&rows),
            [
                ("Claude Code core", "—", cost::compact(16_000).as_str(), "—"),
                ("Managed", "2", "—", "—"),
                (
                    "User (Default)",
                    "3",
                    cost::compact(1_250).as_str(),
                    cost::compact(400).as_str()
                ),
                (
                    "review-kit",
                    "1",
                    cost::compact(0).as_str(),
                    cost::compact(0).as_str()
                ),
            ]
        );
    }

    #[test]
    fn a_source_row_selects_its_sidebar_group() {
        let rows = by_source(&sample());

        assert_eq!(
            rows.iter()
                .map(|row| (row.mode, row.key.as_deref(), row.icon))
                .collect::<Vec<_>>(),
            [
                (SidebarMode::Sources, None, None),
                (SidebarMode::Sources, Some("managed"), Some(Icon::Managed)),
                (SidebarMode::Sources, Some("user"), Some(Icon::User)),
                (
                    SidebarMode::Sources,
                    Some("plugin:review-kit@example-tools"),
                    Some(Icon::Plugin)
                ),
            ]
        );
    }

    #[test]
    fn a_plugin_that_is_off_is_dimmed_and_other_rows_are_not() {
        let rows = by_source(&sample());

        assert_eq!(
            rows.iter().map(|row| row.dimmed).collect::<Vec<_>>(),
            [false, false, false, true]
        );
    }

    #[test]
    fn the_type_table_lists_the_types_present_in_type_order() {
        let rows = by_type(&sample());

        assert_eq!(
            cells(&rows),
            [
                (
                    "Rules",
                    "1",
                    cost::compact(1_200).as_str(),
                    cost::compact(0).as_str()
                ),
                (
                    "Skills",
                    "2",
                    cost::compact(50).as_str(),
                    cost::compact(400).as_str()
                ),
                (
                    "Agents",
                    "1",
                    cost::compact(0).as_str(),
                    cost::compact(0).as_str()
                ),
                ("Hooks", "1", "—", "—"),
                ("Settings Files", "1", "—", "—"),
            ]
        );
        assert_eq!(
            rows.iter()
                .map(|row| (row.mode, row.key.as_deref()))
                .collect::<Vec<_>>(),
            [
                (SidebarMode::Types, Some("rule")),
                (SidebarMode::Types, Some("skill")),
                (SidebarMode::Types, Some("agent")),
                (SidebarMode::Types, Some("hook")),
                (SidebarMode::Types, Some("settings")),
            ]
        );
    }

    #[test]
    fn an_empty_environment_has_only_the_core_row_and_no_types() {
        let environment = environment(Vec::new(), 0);

        let sources = by_source(&environment);

        assert_eq!(
            sources
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            ["Claude Code core", "User (Default)"]
        );
        assert_eq!(by_type(&environment), Vec::new());
    }

    #[test]
    fn a_row_serializes_dimmed_only_when_true_and_a_core_row_has_a_null_key() {
        let rows = by_source(&sample());

        assert_eq!(
            serde_json::to_value(&rows[0]).unwrap(),
            json!({
                "label": "Claude Code core",
                "icon": null,
                "mode": "sources",
                "key": null,
                "items": "—",
                "everySession": cost::compact(16_000),
                "whenUsed": "—",
            })
        );
        let plugin = serde_json::to_value(&rows[3]).unwrap();
        assert_eq!(plugin["dimmed"], json!(true));
        assert_eq!(plugin["icon"], json!("plugin"));
        assert!(
            serde_json::to_value(&rows[1])
                .unwrap()
                .get("dimmed")
                .is_none()
        );
    }
}
