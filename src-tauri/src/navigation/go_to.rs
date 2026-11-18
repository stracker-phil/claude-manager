//! Go To (the palette's `@`): every item of the environment with where its row lives in each mode, the items
//! opened last first (ADR 0031). Pure; `commands.rs` reads the environment and `recent-items.json`.

use serde::Serialize;
use ts_rs::TS;

use super::RowTarget;
use crate::environment::{EnvItem, Environment};
use crate::list::{Icon, type_icon};
use crate::scan::type_info;

/// An item as Go To lists it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct GoToItem {
    /// The item's id (its row in Sources and Types mode), where its row lives in each mode and whether it loads
    /// into every session.
    #[serde(flatten)]
    pub target: RowTarget,
    pub name: String,
    /// The slug, unless it only repeats the name.
    pub slug: String,
    /// Its type and source: `Skill · User`.
    pub detail: String,
    pub icon: Icon,
    /// One of the items opened last in this environment.
    pub recent: bool,
}

/// Every item of `environment`: those in `recent` first, in that order, then the rest by name (ignoring case).
pub fn items_for(environment: &Environment, recent: &[String]) -> Vec<GoToItem> {
    let mut recents: Vec<GoToItem> = recent
        .iter()
        .filter_map(|id| environment.items.iter().find(|item| item.id == *id))
        .map(|item| go_to_item(item, true))
        .collect();
    let mut others: Vec<GoToItem> = environment
        .items
        .iter()
        .filter(|item| !recent.contains(&item.id))
        .map(|item| go_to_item(item, false))
        .collect();
    others.sort_by_cached_key(|item| item.name.to_lowercase());
    recents.append(&mut others);
    recents
}

/// How Go To lists `item`; `recent` when it was opened lately.
pub fn go_to_item(item: &EnvItem, recent: bool) -> GoToItem {
    GoToItem {
        target: RowTarget::item(item),
        name: item.name.clone(),
        slug: if item.slug.eq_ignore_ascii_case(&item.name) {
            String::new()
        } else {
            item.slug.clone()
        },
        detail: format!(
            "{} · {}",
            type_info(item.item_type).label,
            item.source_label
        ),
        icon: type_icon(item.item_type),
        recent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{self, Cost};
    use crate::environment::{ItemState, ProfileInfo};
    use crate::list::item_places;
    use crate::scan::{Item, ItemType, Source};
    use std::path::Path;

    fn env_item(
        source: Source,
        item_type: ItemType,
        slug: &str,
        name: &str,
        every_session: u32,
        state: ItemState,
    ) -> EnvItem {
        let item = Item::new(source, item_type, slug, slug.into(), name.into());
        EnvItem::new(
            &item,
            Cost {
                every_session,
                when_used: 0,
            },
            state,
            None,
        )
    }

    fn skill(slug: &str, name: &str) -> EnvItem {
        env_item(
            Source::User,
            ItemType::Skill,
            slug,
            name,
            10,
            ItemState::Active,
        )
    }

    fn environment(items: Vec<EnvItem>) -> Environment {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items,
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &cost::Budget::from(0)),
        }
    }

    fn ids(items: &[GoToItem]) -> Vec<&str> {
        items.iter().map(|item| item.target.id.as_str()).collect()
    }

    fn recent(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    #[test]
    fn items_without_history_are_sorted_by_name_ignoring_case() {
        let environment = environment(vec![
            skill("zeta", "zeta"),
            skill("alpha", "Beta"),
            skill("gamma", "alpha"),
        ]);

        let items = items_for(&environment, &[]);

        assert_eq!(
            ids(&items),
            ["user/skill/gamma", "user/skill/alpha", "user/skill/zeta"]
        );
        assert!(items.iter().all(|item| !item.recent));
    }

    #[test]
    fn recent_items_come_first_in_their_order_and_are_flagged() {
        let environment = environment(vec![
            skill("a", "A"),
            skill("b", "B"),
            skill("c", "C"),
            skill("d", "D"),
        ]);

        let items = items_for(&environment, &recent(&["user/skill/c", "user/skill/a"]));

        assert_eq!(
            ids(&items),
            [
                "user/skill/c",
                "user/skill/a",
                "user/skill/b",
                "user/skill/d"
            ]
        );
        assert_eq!(
            items.iter().map(|item| item.recent).collect::<Vec<_>>(),
            [true, true, false, false]
        );
    }

    #[test]
    fn recent_ids_that_left_the_environment_are_skipped() {
        let environment = environment(vec![skill("a", "A"), skill("b", "B")]);

        let items = items_for(&environment, &recent(&["user/skill/gone", "user/skill/b"]));

        assert_eq!(ids(&items), ["user/skill/b", "user/skill/a"]);
    }

    #[test]
    fn an_empty_environment_has_no_items() {
        assert!(items_for(&environment(Vec::new()), &recent(&["x"])).is_empty());
    }

    #[test]
    fn the_slug_is_left_out_when_it_only_repeats_the_name() {
        let environment = environment(vec![
            skill("Release-Notes", "release-notes"),
            skill("rn", "Alpha notes"),
        ]);

        let slugs: Vec<(String, String)> = items_for(&environment, &[])
            .into_iter()
            .map(|item| (item.target.id, item.slug))
            .collect();

        assert_eq!(
            slugs,
            [
                ("user/skill/rn".into(), "rn".into()),
                ("user/skill/Release-Notes".into(), String::new()),
            ]
        );
    }

    #[test]
    fn the_detail_names_the_type_and_the_source() {
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let environment = environment(vec![
            skill("a", "A"),
            env_item(
                Source::ProjectLocal,
                ItemType::McpServer,
                "db",
                "db",
                0,
                ItemState::Active,
            ),
            env_item(
                plugin,
                ItemType::Agent,
                "auditor",
                "Auditor",
                0,
                ItemState::Active,
            ),
        ]);

        let details: Vec<(String, String)> = items_for(&environment, &[])
            .into_iter()
            .map(|item| (item.name, item.detail))
            .collect();

        assert_eq!(
            details,
            [
                ("A".into(), "Skill · User".into()),
                ("Auditor".into(), "Agent · review-kit".into()),
                ("db".into(), "MCP server · Project (Only You)".into()),
            ]
        );
    }

    #[test]
    fn the_icon_and_places_are_those_of_the_item() {
        let source = env_item(
            Source::Project,
            ItemType::Rule,
            "style",
            "Style",
            5,
            ItemState::Active,
        );
        let environment = environment(vec![source.clone()]);

        let items = items_for(&environment, &[]);

        assert_eq!(items[0].icon, type_icon(ItemType::Rule));
        assert_eq!(items[0].target.places, item_places(&source));
    }

    #[test]
    fn every_session_is_set_only_for_active_items_with_a_cost() {
        let environment = environment(vec![
            env_item(
                Source::User,
                ItemType::Rule,
                "costly",
                "Costly",
                5,
                ItemState::Active,
            ),
            env_item(
                Source::User,
                ItemType::Rule,
                "free",
                "Free",
                0,
                ItemState::Active,
            ),
            env_item(
                Source::User,
                ItemType::Rule,
                "shadowed",
                "Shadowed",
                5,
                ItemState::Shadowed,
            ),
        ]);

        let flags: Vec<(String, bool)> = items_for(&environment, &[])
            .into_iter()
            .map(|item| (item.name, item.target.every_session))
            .collect();

        assert_eq!(
            flags,
            [
                ("Costly".into(), true),
                ("Free".into(), false),
                ("Shadowed".into(), false),
            ]
        );
    }

    #[test]
    fn go_to_items_serialize_with_camel_case_fields() {
        let environment = environment(vec![skill("a", "A")]);

        let value =
            serde_json::to_value(items_for(&environment, &recent(&["user/skill/a"]))).unwrap();

        let item = &value[0];
        assert_eq!(item["id"], "user/skill/a");
        assert_eq!(item["everySession"], true);
        assert_eq!(item["recent"], true);
        assert_eq!(item["slug"], "");
        assert_eq!(item["detail"], "Skill · User");
    }
}
