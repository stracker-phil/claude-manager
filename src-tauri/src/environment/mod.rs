//! An environment: a profile, optionally a project, with the installed plugins and the managed settings, resolved
//! as Claude Code would. `resolve` is the pure core: it takes a scan and decides which items load (shadowing,
//! MCP approval, the active output style, plugins and connectors that are off), what each costs and what the
//! environment costs. `session` holds the
//! open environment, `listings` the answers of `claude mcp list`, `profiles` and `selection` find and remember profiles and projects, `watcher` notices
//! changed files.

pub mod commands;
mod item;
pub mod lifecycle;
pub mod listings;
pub mod measure;
pub mod profiles;
mod recent;
mod rules;
pub mod selection;
pub mod session;
mod switched_off;
pub mod switching;
pub mod watcher;

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::cost::{self, Budget, CostContext, Totals};
use crate::scan::{Problem, Scan};
use crate::sessions::Observed;

pub use item::{EnvItem, ItemState, file_item};
pub use measure::Measure;
pub use profiles::ProfileInfo;
pub use selection::ProjectInfo;

/// The open environment as the page sees it.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub profile: ProfileInfo,
    pub project: Option<ProjectInfo>,
    /// Every item in source order, losers and items that don't load included.
    pub items: Vec<EnvItem>,
    pub problems: Vec<Problem>,
    /// Only items that load count.
    pub totals: Totals,
    /// The `model` setting that wins (`opus`, `sonnet[1m]`); `None` leaves Claude Code's default.
    pub model: Option<String>,
    /// The `outputStyle` setting that wins; `None` is Claude Code's default style.
    pub output_style: Option<String>,
    /// `claude mcp list` hasn't answered yet: the Connectors (and their cost) are still missing.
    pub connectors_pending: bool,
    /// The model, the window and the core share the totals use.
    #[serde(skip)]
    #[ts(skip)]
    pub measure: Measure,
}

/// What resolving needs besides the scan.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveContext {
    pub profile: ProfileInfo,
    pub project: Option<ProjectInfo>,
    /// Claude Code's own share of every session, the warning threshold and the default window (Settings).
    pub budget: Budget,
    /// What the latest session logs say; `None` leaves the model, the window and the core to the settings.
    pub observed: Option<Observed>,
    /// What the profile's `.claude.json` keeps for the project (MCP approvals, servers switched off in `/mcp`).
    pub project_state: Option<Map<String, Value>>,
}

/// What an item's cost depends on in this environment.
pub fn cost_context(context: &ResolveContext) -> CostContext {
    CostContext {
        project_root: context
            .project
            .as_ref()
            .map(|project| PathBuf::from(&project.path)),
    }
}

/// Resolves `scan` as Claude Code would load it.
pub fn resolve(scan: &Scan, context: &ResolveContext) -> Environment {
    let cost_context = cost_context(context);
    let model = rules::setting_text(&scan.items, "model");
    let output_style = rules::setting_text(&scan.items, "outputStyle");
    let states = rules::states(
        &scan.items,
        output_style.as_deref(),
        context.project_state.as_ref(),
    );
    let items: Vec<EnvItem> = scan
        .items
        .iter()
        .zip(states)
        .map(|(item, (state, shadowed_by))| {
            let off =
                switched_off::switched_off(item, &scan.plugins, context.project_state.as_ref());
            let cost = cost::item_cost(item, &cost_context);
            match off {
                Some((state, reason)) => EnvItem {
                    state_reason: Some(reason),
                    ..EnvItem::new(item, cost, state, None)
                },
                None => EnvItem::new(item, cost, state, shadowed_by),
            }
        })
        .collect();
    let measure = Measure::new(model.as_deref(), context.observed.as_ref(), &context.budget);
    let totals = cost::totals(
        items
            .iter()
            .filter(|item| item.state == ItemState::Active)
            .map(|item| (item.item_type, item.cost)),
        measure.core_tokens,
    )
    .within(&context.budget, measure.window);
    Environment {
        profile: context.profile.clone(),
        project: context.project.clone(),
        items,
        problems: scan.problems.clone(),
        totals,
        model,
        output_style,
        connectors_pending: scan.connectors_pending,
        measure,
    }
}

/// The number the winning settings file gives `key` (`cleanupPeriodDays`).
pub fn setting_number(scan: &Scan, key: &str) -> Option<f64> {
    rules::setting_number(&scan.items, key)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::scan::{Item, ItemType, ProblemKind, Source};

    const CORE: u32 = 100;
    const PROJECT: &str = "/w/projects/app";

    fn paths() -> ClaudePaths {
        ClaudePaths::in_world(Path::new("/w"))
    }

    fn context(project: Option<&str>, project_state: Option<Map<String, Value>>) -> ResolveContext {
        let paths = paths();
        ResolveContext {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: project.map(|root| ProjectInfo::new(&paths, Path::new(root))),
            budget: CORE.into(),
            observed: None,
            project_state,
        }
    }

    fn scan_of(items: Vec<Item>) -> Scan {
        Scan {
            items,
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        }
    }

    fn item(source: Source, item_type: ItemType, slug: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), slug.into())
    }

    fn with_body(mut item: Item, body: &str) -> Item {
        item.body = body.into();
        item
    }

    fn settings(source: Source, content: Value) -> Item {
        Item {
            config: Some(content),
            ..item(source, ItemType::Settings, "settings.json")
        }
    }

    fn mcp_server(source: Source, slug: &str) -> Item {
        Item {
            description: "node tools/server.js".into(),
            ..item(source, ItemType::McpServer, slug)
        }
    }

    fn approvals(value: Value) -> Option<Map<String, Value>> {
        value.as_object().cloned()
    }

    #[test]
    fn the_environment_keeps_the_scans_items_in_order_and_its_problems() {
        let mut scan = scan_of(vec![
            item(Source::User, ItemType::Rule, "b-rule"),
            item(Source::Project, ItemType::Rule, "a-rule"),
        ]);
        scan.problems.push(crate::scan::Problem::new(
            Path::new("/w/home/.claude/skills/x/SKILL.md"),
            ProblemKind::InvalidFrontmatter,
            "bad",
        ));

        let environment = resolve(&scan, &context(Some(PROJECT), None));

        assert_eq!(
            environment
                .items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["user/rule/b-rule", "project/rule/a-rule"]
        );
        assert_eq!(environment.problems, scan.problems);
        assert_eq!(environment.profile, context(None, None).profile);
        assert_eq!(environment.project, context(Some(PROJECT), None).project);
    }

    #[test]
    fn an_environment_without_a_project_has_none() {
        let environment = resolve(&scan_of(Vec::new()), &context(None, None));

        assert_eq!(environment.project, None);
        assert!(environment.items.is_empty());
        assert_eq!(environment.totals.every_session, CORE);
    }

    #[test]
    fn the_budget_sets_the_warning_threshold_and_the_default_window() {
        for (warn_above, warns) in [(CORE - 1, true), (CORE, false)] {
            let mut ctx = context(None, None);
            ctx.budget = Budget {
                core_tokens: CORE,
                warn_above,
                default_window: 1_000_000,
            };

            let totals = resolve(&scan_of(Vec::new()), &ctx).totals;

            assert_eq!(totals.warning, warns, "{warn_above}");
            assert_eq!(
                totals
                    .windows
                    .iter()
                    .map(|share| share.window)
                    .collect::<Vec<_>>(),
                [1_000_000]
            );
        }
    }

    #[test]
    fn the_winning_model_and_output_style_settings_are_reported() {
        let scan = scan_of(vec![
            settings(
                Source::User,
                json!({ "model": "opus", "outputStyle": "Concise" }),
            ),
            settings(Source::ProjectLocal, json!({ "model": "sonnet[1m]" })),
            settings(
                Source::Project,
                json!({ "model": "haiku", "outputStyle": " " }),
            ),
        ]);

        let environment = resolve(&scan, &context(Some(PROJECT), None));

        assert_eq!(environment.model.as_deref(), Some("sonnet[1m]"));
        assert_eq!(environment.output_style.as_deref(), Some("Concise"));
    }

    #[test]
    fn the_context_share_uses_the_window_of_the_winning_model_setting_or_the_default() {
        let with_model = |model: Option<&str>| {
            let items = model
                .map(|model| settings(Source::User, json!({ "model": model })))
                .into_iter()
                .collect();
            let mut ctx = context(None, None);
            ctx.budget.core_tokens = 20_000;
            resolve(&scan_of(items), &ctx).totals.context
        };

        assert_eq!(with_model(None), "10% of context");
        assert_eq!(with_model(Some("opus")), "10% of context");
        assert_eq!(with_model(Some("sonnet[1m]")), "2% of context");
    }

    #[test]
    fn an_observed_session_decides_the_model_the_window_and_the_core() {
        let mut ctx = context(None, None);
        ctx.observed = Some(Observed {
            model: "claude-opus-5-5".into(),
            large_window: true,
            start_tokens: None,
            started: Some("2026-11-10T09:00:00Z".into()),
            core_tokens: Some(14_500),
        });
        let scan = scan_of(vec![settings(Source::User, json!({ "model": "haiku" }))]);

        let environment = resolve(&scan, &ctx);

        assert_eq!(environment.model.as_deref(), Some("haiku"));
        assert_eq!(
            environment.measure.model.as_deref(),
            Some("claude-opus-5-5")
        );
        assert_eq!(environment.measure.window, 1_000_000);
        assert_eq!(environment.totals.core, 14_500);
        assert_eq!(environment.totals.every_session, 14_500);
        assert_eq!(environment.totals.windows[0].window, 1_000_000);
    }

    fn observed_with_core(core_tokens: Option<u32>) -> Observed {
        Observed {
            model: "claude-opus-5-5".into(),
            large_window: false,
            start_tokens: Some(20_000),
            started: Some("2026-11-10T09:00:00Z".into()),
            core_tokens,
        }
    }

    fn rule_scan() -> Scan {
        scan_of(vec![with_body(
            item(Source::User, ItemType::Rule, "style"),
            "Answer briefly and prefer plain words over jargon in every reply.",
        )])
    }

    #[test]
    fn a_measured_core_does_not_depend_on_the_items_so_more_items_make_a_higher_total() {
        let mut ctx = context(None, None);
        ctx.observed = Some(observed_with_core(Some(14_000)));

        let without_items = resolve(&scan_of(Vec::new()), &ctx);
        let with_items = resolve(&rule_scan(), &ctx);

        let items = with_items.items[0].cost.every_session;
        assert!(items > 0);
        assert_eq!(without_items.totals.core, 14_000);
        assert_eq!(with_items.totals.core, 14_000);
        assert_eq!(without_items.totals.every_session, 14_000);
        assert_eq!(with_items.totals.every_session, 14_000 + items);
        assert_eq!(
            with_items.measure.core_measured.as_deref(),
            Some("2026-11-10T09:00:00Z")
        );
    }

    #[test]
    fn an_observation_without_a_measured_core_leaves_the_core_to_the_settings() {
        let mut ctx = context(None, None);
        ctx.observed = Some(observed_with_core(None));

        let environment = resolve(&rule_scan(), &ctx);

        assert_eq!(environment.totals.core, CORE);
        assert_eq!(environment.measure.core_measured, None);
    }

    #[test]
    fn without_settings_there_is_no_model_and_no_output_style() {
        let environment = resolve(&scan_of(Vec::new()), &context(None, None));

        assert_eq!(environment.model, None);
        assert_eq!(environment.output_style, None);
    }

    #[test]
    fn a_server_waiting_for_approval_is_listed_but_does_not_count_until_approved() {
        let scan = scan_of(vec![mcp_server(Source::Project, "db")]);

        let waiting = resolve(&scan, &context(Some(PROJECT), None));
        let approved = resolve(
            &scan,
            &context(
                Some(PROJECT),
                approvals(json!({ "enabledMcpjsonServers": ["db"] })),
            ),
        );

        assert_eq!(waiting.items[0].state, ItemState::NeedsApproval);
        assert!(waiting.items[0].cost.every_session > 0);
        assert_eq!(waiting.totals.every_session, CORE);
        assert_eq!(approved.items[0].state, ItemState::Active);
        assert_eq!(
            approved.totals.every_session,
            CORE + approved.items[0].cost.every_session
        );
    }

    fn connector_with_health(name: &str, health: &str) -> Item {
        Item {
            config: Some(json!({ "health": health })),
            ..mcp_server(Source::Connectors, name)
        }
    }

    #[test]
    fn items_of_a_plugin_that_is_off_are_listed_with_the_reason_and_do_not_count() {
        let plugin_id = "review-kit@example-tools";
        let source = Source::Plugin {
            id: plugin_id.into(),
        };
        let mut scan = scan_of(vec![with_body(
            item(source, ItemType::Skill, "review-kit:checklist"),
            "Walk through the checklist before every review.",
        )]);
        scan.plugins.push(crate::scan::PluginInfo {
            id: plugin_id.into(),
            name: "review-kit".into(),
            root: "/w/home/.claude/plugins/review-kit".into(),
            enabled: false,
            version: None,
            description: None,
            marketplace: "example-tools".into(),
            marketplace_source: None,
            scope: None,
            switches: vec![crate::scan::PluginSwitch {
                file: "/w/home/.claude/settings.json".into(),
                label: "User settings".into(),
                on: false,
            }],
        });

        let environment = resolve(&scan, &context(None, None));

        let listed = &environment.items[0];
        assert_eq!(listed.state, ItemState::PluginDisabled);
        assert_eq!(
            listed.state_reason.as_deref(),
            Some("Plugin turned off in User settings")
        );
        assert!(listed.cost.when_used > 0);
        assert_eq!(environment.totals.every_session, CORE);
        assert_eq!(environment.totals.when_used, 0);
    }

    #[test]
    fn a_connector_switched_off_for_the_project_is_disabled_and_does_not_count() {
        let scan = scan_of(vec![connector_with_health("Calendar", "connected")]);
        let state = approvals(json!({ "disabledMcpServers": ["Calendar"] }));

        let in_project = resolve(&scan, &context(Some(PROJECT), state.clone()));
        let without_project = resolve(&scan, &context(None, None));

        assert_eq!(in_project.items[0].state, ItemState::Disabled);
        assert_eq!(
            in_project.items[0].state_reason.as_deref(),
            Some("Turned off for this project in /mcp")
        );
        assert_eq!(in_project.totals.every_session, CORE);
        assert_eq!(without_project.items[0].state, ItemState::Active);
        assert_eq!(without_project.items[0].state_reason, None);
    }

    #[test]
    fn a_connector_that_is_not_connected_is_unavailable_and_only_a_connected_one_counts() {
        let scan = scan_of(vec![
            connector_with_health("Calendar", "needsAuth"),
            connector_with_health("Drive", "connected"),
        ]);

        let environment = resolve(&scan, &context(None, None));

        assert_eq!(environment.items[0].state, ItemState::Unavailable);
        assert_eq!(
            environment.items[0].state_reason.as_deref(),
            Some("Not loaded until you sign in with /mcp in Claude Code")
        );
        assert_eq!(environment.items[1].state, ItemState::Active);
        assert_eq!(
            environment.totals.every_session,
            CORE + environment.items[1].cost.every_session
        );
    }

    #[test]
    fn an_item_serializes_its_reason_only_when_it_has_one() {
        let scan = scan_of(vec![
            connector_with_health("Calendar", "failed"),
            connector_with_health("Drive", "connected"),
        ]);

        let json = serde_json::to_value(resolve(&scan, &context(None, None))).unwrap();

        assert_eq!(json["items"][0]["state"], "unavailable");
        assert_eq!(
            json["items"][0]["stateReason"],
            "Not loaded: Claude Code couldn't connect"
        );
        assert!(json["items"][1].get("stateReason").is_none());
    }

    #[test]
    fn a_shadowed_item_is_listed_with_its_winner_but_does_not_count() {
        let body = "Run the release steps one by one and report each result.";
        let scan = scan_of(vec![
            with_body(item(Source::Project, ItemType::Skill, "release"), body),
            with_body(item(Source::User, ItemType::Skill, "release"), body),
        ]);

        let environment = resolve(&scan, &context(Some(PROJECT), None));

        assert_eq!(environment.items[0].state, ItemState::Shadowed);
        assert_eq!(
            environment.items[0].shadowed_by.as_deref(),
            Some("user/skill/release")
        );
        assert_eq!(environment.items[1].state, ItemState::Active);
        assert_eq!(environment.items[1].shadowed_by, None);
        assert!(environment.items[1].cost.when_used > 0);
        assert_eq!(
            environment.totals.when_used,
            environment.items[1].cost.when_used
        );
    }

    #[test]
    fn an_output_style_counts_only_while_the_settings_choose_it() {
        let style = with_body(
            item(Source::User, ItemType::OutputStyle, "concise"),
            "Answer with the code or the command first.",
        );
        let unchosen = scan_of(vec![style.clone()]);
        let chosen = scan_of(vec![
            style,
            settings(Source::User, json!({ "outputStyle": "concise" })),
        ]);

        let without = resolve(&unchosen, &context(None, None));
        let with = resolve(&chosen, &context(None, None));

        assert_eq!(without.items[0].state, ItemState::InactiveStyle);
        assert_eq!(without.totals.every_session, CORE);
        assert_eq!(with.items[0].state, ItemState::Active);
        assert_eq!(
            with.totals.every_session,
            CORE + with.items[0].cost.every_session
        );
    }

    #[test]
    fn a_subfolder_claude_md_costs_only_when_used_while_a_project_is_open() {
        let mut nested = item(Source::Project, ItemType::ClaudeMd, "CLAUDE.md");
        nested.path = Some(Path::new(PROJECT).join("packages/api/CLAUDE.md"));
        nested.body = "The API package exposes the public routes of the app.".into();
        let scan = scan_of(vec![nested]);

        let in_project = resolve(&scan, &context(Some(PROJECT), None));
        let without_project = resolve(&scan, &context(None, None));

        assert_eq!(in_project.items[0].cost.every_session, 0);
        assert!(in_project.items[0].cost.when_used > 0);
        assert!(without_project.items[0].cost.every_session > 0);
        assert_eq!(without_project.items[0].cost.when_used, 0);
    }

    #[test]
    fn the_core_share_comes_from_the_context() {
        let mut ctx = context(None, None);
        ctx.budget.core_tokens = 16_000;

        let environment = resolve(&scan_of(Vec::new()), &ctx);

        assert_eq!(environment.totals.core, 16_000);
        assert_eq!(environment.totals.every_session, 16_000);
    }

    #[test]
    fn an_item_serializes_with_the_names_and_states_the_page_reads() {
        let scan = scan_of(vec![
            mcp_server(Source::Project, "db"),
            with_body(item(Source::User, ItemType::OutputStyle, "plain"), "x"),
            with_body(item(Source::Project, ItemType::Skill, "release"), "x"),
            with_body(item(Source::User, ItemType::Skill, "release"), "x"),
            item(Source::User, ItemType::Rule, "style"),
        ]);

        let environment = resolve(&scan, &context(None, None));
        let json = serde_json::to_value(&environment).unwrap();

        let states: Vec<&str> = json["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["state"].as_str().unwrap())
            .collect();
        assert_eq!(
            states,
            [
                "needsApproval",
                "inactiveStyle",
                "shadowed",
                "active",
                "active"
            ]
        );
        assert_eq!(json["items"][2]["shadowedBy"], "user/skill/release");
        assert_eq!(json["items"][3]["shadowedBy"], Value::Null);
        assert_eq!(json["items"][0]["type"], "mcpServer");
        assert_eq!(json["items"][0]["sourceLabel"], "Project");
        assert_eq!(json["model"], Value::Null);
        assert_eq!(json["outputStyle"], Value::Null);
        assert_eq!(json["profile"]["isDefault"], true);
    }
}
