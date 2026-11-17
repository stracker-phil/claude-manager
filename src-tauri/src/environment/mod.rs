//! An environment: a profile, optionally a project, with the enabled plugins and the managed settings, resolved
//! as Claude Code would. `resolve` is the pure core: it takes a scan and decides which items load (shadowing,
//! MCP approval, the active output style), what each costs and what the environment costs. `session` holds the
//! open environment, `listings` the answers of `claude mcp list`, `profiles` and `selection` find and remember profiles and projects, `watcher` notices
//! changed files.

pub mod commands;
mod item;
pub mod lifecycle;
pub mod listings;
pub mod profiles;
mod recent;
mod rules;
pub mod selection;
pub mod session;
pub mod watcher;

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::cost::{self, CostContext, Totals};
use crate::scan::{Problem, Scan};

pub use item::{EnvItem, ItemState};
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
}

/// What resolving needs besides the scan.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveContext {
    pub profile: ProfileInfo,
    pub project: Option<ProjectInfo>,
    /// Claude Code's own share of every session (Settings).
    pub core_tokens: u32,
    /// What the profile's `.claude.json` keeps for the project (MCP approvals).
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
            EnvItem::new(
                item,
                cost::item_cost(item, &cost_context),
                state,
                shadowed_by,
            )
        })
        .collect();
    let totals = cost::totals(
        items
            .iter()
            .filter(|item| item.state == ItemState::Active)
            .map(|item| (item.item_type, item.cost)),
        context.core_tokens,
    )
    .for_model(model.as_deref());
    Environment {
        profile: context.profile.clone(),
        project: context.project.clone(),
        items,
        problems: scan.problems.clone(),
        totals,
        model,
        output_style,
        connectors_pending: scan.connectors_pending,
    }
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
            core_tokens: CORE,
            project_state,
        }
    }

    fn scan_of(items: Vec<Item>) -> Scan {
        Scan {
            items,
            problems: Vec::new(),
            connectors_pending: false,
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
    fn the_context_share_uses_the_window_of_the_winning_model() {
        let with_model = |model: Option<&str>| {
            let items = model
                .map(|model| settings(Source::User, json!({ "model": model })))
                .into_iter()
                .collect();
            let mut ctx = context(None, None);
            ctx.core_tokens = 20_000;
            resolve(&scan_of(items), &ctx).totals.context
        };

        assert_eq!(with_model(None), "10% of context");
        assert_eq!(with_model(Some("opus")), "10% of context");
        assert_eq!(with_model(Some("sonnet[1m]")), "2% of context");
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
        ctx.core_tokens = 16_000;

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
