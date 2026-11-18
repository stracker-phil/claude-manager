//! What each sidebar group of Sources or Types mode holds, before any search or filter: its items and what they
//! add every session and when used. The overview's tables and a group's summary read it.

use super::figures::active_cost;
use super::filter::Filter;
use super::sections::in_group;
use super::{Icon, ListQuery, sidebar};
use crate::environment::{EnvItem, Environment};
use crate::scan::ItemType;
use crate::store::ui::SidebarMode;

/// One sidebar group's items and their cost.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupTally {
    pub key: String,
    pub label: String,
    pub icon: Icon,
    /// A plugin that is turned off.
    pub dimmed: bool,
    pub count: u32,
    pub every_session: u32,
    pub when_used: u32,
    /// Some item of it can cost tokens in context (not only hooks and settings files).
    pub reaches_context: bool,
}

/// Every group of `mode` (Sources or Types) in sidebar order.
pub fn group_tallies(environment: &Environment, mode: SidebarMode) -> Vec<GroupTally> {
    let filter = Filter::new(&ListQuery::default());
    sidebar::item_groups(environment, mode, &filter, None, false)
        .iter()
        .flat_map(|section| &section.groups)
        .map(|group| {
            let items: Vec<&EnvItem> = environment
                .items
                .iter()
                .filter(|item| in_group(item, mode, Some(&group.key)))
                .collect();
            let (every_session, when_used) = items
                .iter()
                .map(|item| active_cost(item))
                .fold((0u32, 0u32), |(every, when), (e, w)| {
                    (every.saturating_add(e), when.saturating_add(w))
                });
            GroupTally {
                key: group.key.clone(),
                label: group.label.clone(),
                icon: group.icon,
                dimmed: group.dimmed,
                count: items.len() as u32,
                every_session,
                when_used,
                reaches_context: items.iter().any(|item| reaches_context(item.item_type)),
            }
        })
        .collect()
}

/// The group of `mode` keyed `key`, if the sidebar shows it.
pub fn group_tally(environment: &Environment, mode: SidebarMode, key: &str) -> Option<GroupTally> {
    group_tallies(environment, mode)
        .into_iter()
        .find(|tally| tally.key == key)
}

/// Hooks run outside the context and settings files configure it; every other type can cost tokens there.
pub fn reaches_context(item_type: ItemType) -> bool {
    !matches!(item_type, ItemType::Hook | ItemType::Settings)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{self, Cost};
    use crate::environment::{ItemState, ProfileInfo};
    use crate::scan::{Item, Source};

    type Spec = (Item, Cost, ItemState);

    fn spec(source: Source, item_type: ItemType, slug: &str, cost: Cost, state: ItemState) -> Spec {
        (
            Item::new(source, item_type, slug, slug.into(), slug.into()),
            cost,
            state,
        )
    }

    fn environment(specs: Vec<Spec>) -> Environment {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items: specs
                .iter()
                .map(|(item, cost, state)| EnvItem::new(item, *cost, *state, None))
                .collect(),
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &crate::cost::Budget::from(0)),
        }
    }

    fn cost(every_session: u32, when_used: u32) -> Cost {
        Cost {
            every_session,
            when_used,
        }
    }

    fn sample() -> Environment {
        environment(vec![
            spec(
                Source::User,
                ItemType::Rule,
                "style",
                cost(100, 0),
                ItemState::Active,
            ),
            spec(
                Source::User,
                ItemType::Skill,
                "release-notes",
                cost(50, 400),
                ItemState::Active,
            ),
            spec(
                Source::User,
                ItemType::Skill,
                "retired",
                cost(7_000, 3_000),
                ItemState::Shadowed,
            ),
            spec(
                Source::User,
                ItemType::Hook,
                "Stop",
                cost(0, 0),
                ItemState::Active,
            ),
            spec(
                Source::Project,
                ItemType::Settings,
                "settings.json",
                cost(0, 0),
                ItemState::Active,
            ),
        ])
    }

    fn tally_of(tallies: &[GroupTally], key: &str) -> GroupTally {
        tallies
            .iter()
            .find(|tally| tally.key == key)
            .unwrap_or_else(|| panic!("no group `{key}`"))
            .clone()
    }

    #[test]
    fn source_tallies_count_every_item_and_add_only_the_costs_of_active_ones() {
        let tallies = group_tallies(&sample(), SidebarMode::Sources);

        assert_eq!(
            tallies
                .iter()
                .map(|tally| tally.key.as_str())
                .collect::<Vec<_>>(),
            ["user", "project"]
        );
        assert_eq!(
            tally_of(&tallies, "user"),
            GroupTally {
                key: "user".into(),
                label: "User (Default)".into(),
                icon: Icon::User,
                dimmed: false,
                count: 4,
                every_session: 150,
                when_used: 400,
                reaches_context: true,
            }
        );
    }

    #[test]
    fn type_tallies_follow_the_type_order_and_list_the_types_present() {
        let tallies = group_tallies(&sample(), SidebarMode::Types);

        assert_eq!(
            tallies
                .iter()
                .map(|tally| (tally.key.as_str(), tally.count))
                .collect::<Vec<_>>(),
            [("rule", 1), ("skill", 2), ("hook", 1), ("settings", 1)]
        );
        let skills = tally_of(&tallies, "skill");
        assert_eq!((skills.every_session, skills.when_used), (50, 400));
    }

    #[test]
    fn a_group_of_only_hooks_and_settings_does_not_reach_the_context() {
        let tallies = group_tallies(&sample(), SidebarMode::Types);

        for (key, expected) in [
            ("rule", true),
            ("skill", true),
            ("hook", false),
            ("settings", false),
        ] {
            assert_eq!(tally_of(&tallies, key).reaches_context, expected, "{key}");
        }
    }

    #[test]
    fn a_source_with_a_hook_and_a_rule_reaches_the_context() {
        let environment = environment(vec![
            spec(
                Source::User,
                ItemType::Hook,
                "Stop",
                cost(0, 0),
                ItemState::Active,
            ),
            spec(
                Source::User,
                ItemType::Rule,
                "style",
                cost(10, 0),
                ItemState::Active,
            ),
        ]);

        assert!(
            group_tally(&environment, SidebarMode::Sources, "user")
                .is_some_and(|tally| tally.reaches_context)
        );
    }

    #[test]
    fn a_plugin_with_every_item_off_is_dimmed_and_adds_nothing() {
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let environment = environment(vec![spec(
            plugin,
            ItemType::Agent,
            "review-kit:auditor",
            cost(25, 600),
            ItemState::PluginDisabled,
        )]);

        let tally = group_tally(
            &environment,
            SidebarMode::Sources,
            "plugin:review-kit@example-tools",
        )
        .unwrap();

        assert!(tally.dimmed);
        assert_eq!(
            (tally.count, tally.every_session, tally.when_used),
            (1, 0, 0)
        );
        assert_eq!(tally.label, "review-kit");
        assert_eq!(tally.icon, Icon::Plugin);
    }

    #[test]
    fn a_group_tally_finds_the_group_by_key_and_is_none_for_an_unknown_one() {
        let environment = sample();

        assert_eq!(
            group_tally(&environment, SidebarMode::Types, "skill").map(|tally| tally.count),
            Some(2)
        );
        assert_eq!(group_tally(&environment, SidebarMode::Types, "agent"), None);
        assert_eq!(
            group_tally(&environment, SidebarMode::Sources, "skill"),
            None
        );
    }

    #[test]
    fn hooks_and_settings_files_do_not_reach_the_context_and_every_other_type_can() {
        for (item_type, expected) in [
            (ItemType::Hook, false),
            (ItemType::Settings, false),
            (ItemType::ClaudeMd, true),
            (ItemType::Rule, true),
            (ItemType::Skill, true),
            (ItemType::Agent, true),
            (ItemType::Command, true),
            (ItemType::McpServer, true),
            (ItemType::OutputStyle, true),
            (ItemType::MemoryNote, true),
        ] {
            assert_eq!(reaches_context(item_type), expected, "{item_type:?}");
        }
    }
}
