//! The environment overview: what a new session costs and in which windows it fits, "Worth a look" (`insights`),
//! the cost broken down by category and item, and the donut of the sidebar's cost summary. Pure: `build` takes the
//! resolved environment and its scan; the page only renders the result (ADR 0001).

pub mod commands;
mod imports;
mod insights;
mod panel;
mod tables;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, CATEGORIES, Category, Totals, WindowShare};
use crate::environment::{EnvItem, Environment};
use crate::list::{Places, item_places};
use crate::scan::Scan;

pub use insights::{Insight, InsightKind, InsightTone};
use insights::{InsightContext, insights};
pub use panel::{ContextPanel, context_panel};
pub use tables::CostRow;

/// What the Environment page says under its title.
const LEAD: &str = "What every new session starts with";
/// What the Environment page says below its tables.
const FOOTNOTE: &str = "Every figure is an estimate from the files’ text. /context in Claude Code shows the real \
     numbers; set Claude Code’s own share in Settings → Claude Code.";

/// What the model line says without a `model` setting.
pub const DEFAULT_MODEL: &str = "Claude Code’s default";

/// A row the overview or the session preview points to; a click selects it in the list.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub label: String,
    /// Muted after the label: the source, or the item an import hangs below.
    pub detail: String,
    /// The row in each mode (`item` in Sources and Types mode, `file` in Files mode), else the sidebar group.
    pub places: Places,
}

impl Link {
    /// The item's row, with its source as the detail.
    pub fn for_item(item: &EnvItem) -> Self {
        Self {
            label: item.name.clone(),
            detail: item.source_label.clone(),
            places: item_places(item),
        }
    }
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub lead: String,
    /// `≈ 18k`, the core share included.
    pub every_session: String,
    pub when_used: String,
    /// How many items the environment has, whether they load or not.
    pub items: String,
    pub windows: Vec<WindowShare>,
    /// The `model` setting that wins, or `DEFAULT_MODEL`.
    pub model: String,
    /// The every-session total is above the warning threshold.
    pub warning: bool,
    pub insights: Vec<Insight>,
    /// Every category with every-session tokens, in list order.
    pub breakdown: Vec<BreakdownCategory>,
    /// The sidebar's donut: the same categories as arcs.
    pub donut: Vec<DonutSegment>,
    /// The sidebar's center text, window bars and model line.
    pub panel: ContextPanel,
    /// Claude Code's core, then each source: items, every session, when used.
    pub by_source: Vec<CostRow>,
    /// Each type the environment has.
    pub by_type: Vec<CostRow>,
    /// That the figures are estimates.
    pub footnote: String,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct BreakdownCategory {
    pub category: Category,
    pub label: String,
    pub tokens: u32,
    /// `16k`.
    pub amount: String,
    /// Of the every-session total: `62%`, `<1%`.
    pub percent: String,
    /// What it holds, most expensive first; none for the core.
    pub items: Vec<BreakdownItem>,
    /// What a category without items is.
    pub note: Option<String>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct BreakdownItem {
    pub link: Link,
    pub amount: String,
}

/// One arc of the donut, as fractions of the full circle starting at the top, clockwise.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DonutSegment {
    pub category: Category,
    pub label: String,
    pub amount: String,
    pub percent: String,
    pub start: f64,
    pub sweep: f64,
}

/// The overview of `environment`; `now` (milliseconds since the epoch) dates the memory notes.
pub fn build(environment: &Environment, scan: &Scan, home: &Path, now: i64) -> Overview {
    let totals = &environment.totals;
    let breakdown = breakdown(environment);
    Overview {
        lead: LEAD.into(),
        every_session: totals.label.clone(),
        when_used: cost::format_tokens(totals.when_used),
        items: environment.items.len().to_string(),
        windows: totals.windows.clone(),
        model: environment
            .model
            .clone()
            .unwrap_or_else(|| DEFAULT_MODEL.into()),
        warning: totals.warning,
        insights: insights(environment, &InsightContext { scan, home, now }),
        donut: donut(&breakdown, totals.every_session),
        panel: panel::context_panel(totals, &environment.measure),
        breakdown,
        by_source: tables::by_source(environment),
        by_type: tables::by_type(environment),
        footnote: FOOTNOTE.into(),
    }
}

/// `part` of `whole` as the app shows it: `62%`, `<1%`.
fn percent(part: u32, whole: u32) -> String {
    if whole == 0 || part == 0 {
        return "0%".into();
    }
    let percent = f64::from(part) / f64::from(whole) * 100.0;
    if percent < 1.0 {
        "<1%".into()
    } else {
        format!("{}%", percent.round())
    }
}

fn breakdown(environment: &Environment) -> Vec<BreakdownCategory> {
    let total = environment.totals.every_session;
    environment
        .totals
        .categories
        .iter()
        .filter(|category| category.tokens > 0)
        .map(|category| BreakdownCategory {
            category: category.category,
            label: category.label.clone(),
            tokens: category.tokens,
            amount: cost::compact(category.tokens),
            percent: percent(category.tokens, total),
            note: (category.category == Category::Core).then(|| environment.measure.core_note()),
            items: category_items(environment, category.category)
                .into_iter()
                .map(breakdown_item)
                .collect(),
        })
        .collect()
}

/// The items of `category` that load every session, most expensive first.
fn category_items(environment: &Environment, category: Category) -> Vec<&EnvItem> {
    let mut items: Vec<_> = environment
        .items
        .iter()
        .filter(|item| {
            item.loads_every_session() && cost::category_of(item.item_type) == Some(category)
        })
        .collect();
    items.sort_by(|a, b| {
        b.cost
            .every_session
            .cmp(&a.cost.every_session)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    items
}

fn breakdown_item(item: &EnvItem) -> BreakdownItem {
    BreakdownItem {
        link: Link::for_item(item),
        amount: cost::compact(item.cost.every_session),
    }
}

/// The donut of `totals` alone, for a session measured from its log.
pub fn donut_of(totals: &Totals) -> Vec<DonutSegment> {
    let breakdown: Vec<BreakdownCategory> = totals
        .categories
        .iter()
        .filter(|category| category.tokens > 0)
        .map(|category| BreakdownCategory {
            category: category.category,
            label: category.label.clone(),
            tokens: category.tokens,
            amount: cost::compact(category.tokens),
            percent: percent(category.tokens, totals.every_session),
            items: Vec::new(),
            note: None,
        })
        .collect();
    donut(&breakdown, totals.every_session)
}

fn donut(breakdown: &[BreakdownCategory], total: u32) -> Vec<DonutSegment> {
    if total == 0 {
        return Vec::new();
    }
    let mut start = 0.0;
    CATEGORIES
        .iter()
        .filter_map(|category| breakdown.iter().find(|entry| entry.category == *category))
        .map(|entry| {
            let sweep = f64::from(entry.tokens) / f64::from(total);
            let segment = DonutSegment {
                category: entry.category,
                label: entry.label.clone(),
                amount: entry.amount.clone(),
                percent: entry.percent.clone(),
                start,
                sweep,
            };
            start += sweep;
            segment
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::Cost;
    use crate::environment::selection::Selection;
    use crate::environment::{ItemState, Measure, ProfileInfo};
    use crate::scan::{Item, ItemType, Source};
    use crate::sessions::Observed;
    use crate::test_support::demo::seed;
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    const CORE_NOTE: &str =
        "Claude Code’s system prompt and built-in tools; its size is set in Settings";
    const HOME: &str = "/w/home";
    const NOW: i64 = 1_800_000_000_000;

    type Spec = (Item, Cost, ItemState);

    fn item(item_type: ItemType, slug: &str, name: &str) -> Item {
        Item::new(Source::User, item_type, slug, slug.into(), name.into())
    }

    fn active(item: Item, every_session: u32) -> Spec {
        (item, Cost::every_session(every_session), ItemState::Active)
    }

    fn world(specs: Vec<Spec>, core: u32) -> (Environment, Scan) {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let items: Vec<EnvItem> = specs
            .iter()
            .map(|(item, cost, state)| EnvItem::new(item, *cost, *state, None))
            .collect();
        let totals = cost::totals(
            specs
                .iter()
                .filter(|spec| spec.2 == ItemState::Active)
                .map(|spec| (spec.0.item_type, spec.1)),
            core,
        );
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items,
            problems: Vec::new(),
            totals,
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: Measure::new(None, None, &cost::Budget::from(core)),
        };
        let scan = Scan {
            items: specs.into_iter().map(|spec| spec.0).collect(),
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        };
        (environment, scan)
    }

    fn overview_of(world: &(Environment, Scan)) -> Overview {
        build(&world.0, &world.1, Path::new(HOME), NOW)
    }

    /// Core 1000; context files 900 (three of 300); skills 100 (900 when used): 2000 in every session.
    fn sample() -> (Environment, Scan) {
        world(
            vec![
                active(item(ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md"), 300),
                active(item(ItemType::Rule, "beta", "beta rule"), 300),
                active(item(ItemType::Rule, "alpha", "Alpha rule"), 300),
                (
                    item(ItemType::Rule, "lost", "Lost rule"),
                    Cost::every_session(5_000),
                    ItemState::Shadowed,
                ),
                active(item(ItemType::Rule, "free", "Free rule"), 0),
                active(item(ItemType::Hook, "Stop", "Stop"), 999),
                (
                    item(ItemType::Skill, "release", "Release"),
                    Cost {
                        every_session: 100,
                        when_used: 900,
                    },
                    ItemState::Active,
                ),
            ],
            1_000,
        )
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn a_link_to_an_item_is_labelled_with_its_name_and_source_and_carries_its_places() {
        let world = sample();
        let skill = &world.0.items[6];

        assert_eq!(
            Link::for_item(skill),
            Link {
                label: "Release".into(),
                detail: "User".into(),
                places: item_places(skill),
            }
        );
    }

    #[test]
    fn a_scan_finds_its_items_by_id() {
        let (_, scan) = sample();

        let by_id = scan.by_id();

        assert_eq!(by_id.len(), 7);
        assert_eq!(by_id["user/skill/release"].name, "Release");
        assert!(by_id.get("user/skill/gone").is_none());
    }

    #[test]
    fn an_item_loads_every_session_when_it_is_active_and_costs_something() {
        let world = sample();
        let loads: Vec<(&str, bool)> = world
            .0
            .items
            .iter()
            .map(|item| (item.name.as_str(), item.loads_every_session()))
            .collect();

        assert_eq!(
            loads,
            [
                ("CLAUDE.md", true),
                ("beta rule", true),
                ("Alpha rule", true),
                ("Lost rule", false),
                ("Free rule", false),
                ("Stop", true),
                ("Release", true),
            ]
        );
    }

    #[test]
    fn a_part_of_a_whole_reads_as_a_rounded_percent_below_one_percent_or_zero() {
        for (part, whole, expected) in [
            (0, 0, "0%"),
            (5, 0, "0%"),
            (0, 10, "0%"),
            (1, 1_000, "<1%"),
            (995, 100_000, "<1%"),
            (10, 1_000, "1%"),
            (1, 3, "33%"),
            (2, 3, "67%"),
            (62, 100, "62%"),
            (150, 100, "150%"),
        ] {
            assert_eq!(percent(part, whole), expected, "{part}/{whole}");
        }
    }

    #[test]
    fn the_overview_carries_the_totals_the_windows_and_the_warning_flag() {
        let world = sample();

        let overview = overview_of(&world);

        assert_eq!(overview.every_session, "≈ 2k");
        assert_eq!(overview.when_used, "≈ 900");
        assert_eq!(overview.windows, world.0.totals.windows);
        assert!(!overview.warning);
    }

    #[test]
    fn a_total_above_the_warning_threshold_sets_the_flag_and_adds_the_warning_insight() {
        let world = world(
            vec![active(
                item(ItemType::McpServer, "db", "db"),
                cost::WARNING_TOKENS + 1,
            )],
            0,
        );

        let overview = overview_of(&world);

        assert!(overview.warning);
        assert_eq!(overview.insights[0].kind, InsightKind::OverWarning);
    }

    #[test]
    fn the_overview_has_a_lead_a_footnote_and_counts_every_item_loading_or_not() {
        let overview = overview_of(&sample());

        assert_eq!(overview.lead, "What every new session starts with");
        assert_eq!(
            overview.footnote,
            "Every figure is an estimate from the files’ text. /context in Claude Code shows the real \
             numbers; set Claude Code’s own share in Settings → Claude Code."
        );
        assert_eq!(overview.items, "7");
        assert_eq!(overview_of(&world(Vec::new(), 0)).items, "0");
    }

    #[test]
    fn the_overview_tables_start_with_the_core_and_list_the_sources_and_types() {
        let overview = overview_of(&sample());

        assert_eq!(
            overview
                .by_source
                .iter()
                .map(|row| (row.label.as_str(), row.items.as_str()))
                .collect::<Vec<_>>(),
            [("Claude Code core", "—"), ("User (Default)", "7")]
        );
        assert_eq!(overview.by_source[0].every_session, cost::compact(1_000));
        assert_eq!(overview.by_source[1].every_session, cost::compact(1_999));
        assert_eq!(overview.by_source[1].when_used, cost::compact(900));
        assert_eq!(
            overview
                .by_type
                .iter()
                .map(|row| (row.label.as_str(), row.items.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Context Files", "1"),
                ("Rules", "4"),
                ("Skills", "1"),
                ("Hooks", "1")
            ]
        );
    }

    #[test]
    fn the_model_is_the_winning_setting_or_claude_codes_default() {
        for (setting, expected) in [(Some("opus"), "opus"), (None, DEFAULT_MODEL)] {
            let mut world = sample();
            world.0.model = setting.map(String::from);

            assert_eq!(overview_of(&world).model, expected, "{setting:?}");
        }
    }

    #[test]
    fn the_breakdown_keeps_the_categories_that_cost_something_in_list_order() {
        let overview = overview_of(&sample());

        let categories: Vec<(Category, &str, u32, &str, &str)> = overview
            .breakdown
            .iter()
            .map(|entry| {
                (
                    entry.category,
                    entry.label.as_str(),
                    entry.tokens,
                    entry.amount.as_str(),
                    entry.percent.as_str(),
                )
            })
            .collect();
        assert_eq!(
            categories,
            [
                (Category::Core, "Claude Code core", 1_000, "1k", "50%"),
                (Category::ContextFiles, "Context files", 900, "900", "45%"),
                (Category::Skills, "Skills & commands", 100, "100", "5%"),
            ]
        );
    }

    #[test]
    fn only_the_core_has_a_note_and_no_items() {
        let overview = overview_of(&sample());

        let notes: Vec<(Option<&str>, usize)> = overview
            .breakdown
            .iter()
            .map(|entry| (entry.note.as_deref(), entry.items.len()))
            .collect();
        assert_eq!(notes, [(Some(CORE_NOTE), 0), (None, 3), (None, 1)]);
    }

    #[test]
    fn the_core_note_names_the_session_the_core_was_measured_in() {
        let mut world = sample();
        world.0.measure = Measure::new(
            None,
            Some(&Observed {
                model: "claude-opus-5-5".into(),
                large_window: false,
                start_tokens: None,
                started: Some("2026-11-10T12:00:00Z".into()),
                core_tokens: Some(1_000),
            }),
            &cost::Budget::from(0),
        );

        let overview = overview_of(&world);

        assert_eq!(
            overview.breakdown[0].note.as_deref(),
            Some(
                "Claude Code’s system prompt, tools and what it adds to every session: ≈ 1k as your latest session on \
                 Nov 10 measured it"
            )
        );
    }

    #[test]
    fn the_panel_shows_the_measured_window_and_model() {
        let mut world = sample();
        world.0.measure = Measure::new(
            Some("sonnet"),
            Some(&Observed {
                model: "claude-opus-5-5".into(),
                large_window: true,
                start_tokens: None,
                started: None,
                core_tokens: None,
            }),
            &cost::Budget::from(1_000),
        );

        let panel = overview_of(&world).panel;

        assert_eq!(panel.model_line, "Model: claude-opus-5-5 · last session");
        assert_eq!(panel.bars.len(), 1);
        assert_eq!(panel.bars[0].label, "1M context");
        assert_eq!(
            panel.window_note,
            "A recent session on this model held more than 200k tokens, so it runs with the 1M window."
        );
    }

    #[test]
    fn a_categorys_items_are_sorted_by_cost_then_name_and_only_loading_ones_count() {
        let world = sample();

        let overview = overview_of(&world);

        let context_files = &overview.breakdown[1];
        assert_eq!(
            context_files
                .items
                .iter()
                .map(|entry| (entry.link.label.as_str(), entry.amount.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Alpha rule", "300"),
                ("beta rule", "300"),
                ("CLAUDE.md", "300")
            ]
        );
        assert_eq!(
            context_files.items[0].link,
            Link {
                label: "Alpha rule".into(),
                detail: "User".into(),
                places: item_places(&world.0.items[2]),
            }
        );
    }

    #[test]
    fn a_costlier_item_comes_before_a_cheaper_one_whatever_its_name() {
        let world = world(
            vec![
                active(item(ItemType::Rule, "a", "Aardvark"), 10),
                active(item(ItemType::Rule, "z", "Zebra"), 500),
            ],
            0,
        );

        let overview = overview_of(&world);

        assert_eq!(
            overview.breakdown[0]
                .items
                .iter()
                .map(|entry| entry.link.label.as_str())
                .collect::<Vec<_>>(),
            ["Zebra", "Aardvark"]
        );
    }

    #[test]
    fn the_donut_has_an_arc_per_category_starting_at_the_top_and_adding_up_to_the_circle() {
        let overview = overview_of(&sample());

        let arcs: Vec<(Category, &str, &str, &str)> = overview
            .donut
            .iter()
            .map(|arc| {
                (
                    arc.category,
                    arc.label.as_str(),
                    arc.amount.as_str(),
                    arc.percent.as_str(),
                )
            })
            .collect();
        assert_eq!(
            arcs,
            [
                (Category::Core, "Claude Code core", "1k", "50%"),
                (Category::ContextFiles, "Context files", "900", "45%"),
                (Category::Skills, "Skills & commands", "100", "5%"),
            ]
        );
        for (arc, (start, sweep)) in
            overview
                .donut
                .iter()
                .zip([(0.0, 0.5), (0.5, 0.45), (0.95, 0.05)])
        {
            assert_close(arc.start, start);
            assert_close(arc.sweep, sweep);
        }
        let last = overview.donut.last().unwrap();
        assert_close(last.start + last.sweep, 1.0);
    }

    #[test]
    fn the_core_alone_fills_the_whole_donut() {
        let overview = overview_of(&world(Vec::new(), 1_000));

        assert_eq!(overview.donut.len(), 1);
        assert_eq!(overview.donut[0].category, Category::Core);
        assert_close(overview.donut[0].start, 0.0);
        assert_close(overview.donut[0].sweep, 1.0);
    }

    #[test]
    fn the_donut_of_totals_alone_matches_the_overview_donut_of_the_same_totals() {
        let world = sample();

        assert_eq!(donut_of(&world.0.totals), overview_of(&world).donut);
    }

    #[test]
    fn the_donut_of_empty_totals_is_empty() {
        assert_eq!(donut_of(&cost::totals([], 0)), Vec::new());
    }

    #[test]
    fn the_donut_of_totals_lists_the_categories_with_tokens_in_list_order() {
        let totals = cost::totals([(ItemType::Skill, Cost::every_session(1_000))], 3_000);

        let donut = donut_of(&totals);

        assert_eq!(
            donut
                .iter()
                .map(|arc| (arc.category, arc.amount.as_str(), arc.percent.as_str()))
                .collect::<Vec<_>>(),
            [
                (Category::Core, "3k", "75%"),
                (Category::Skills, "1k", "25%")
            ]
        );
        assert_close(donut[1].start, 0.75);
        assert_close(donut[1].sweep, 0.25);
    }

    #[test]
    fn with_nothing_in_every_session_the_donut_and_the_breakdown_are_empty() {
        let overview = overview_of(&world(Vec::new(), 0));

        assert_eq!(overview.every_session, "≈ 0");
        assert_eq!(overview.donut, Vec::new());
        assert_eq!(overview.breakdown, Vec::new());
        assert_eq!(overview.insights, Vec::new());
    }

    #[test]
    fn an_overview_serializes_with_the_names_the_page_reads() {
        let value = serde_json::to_value(overview_of(&sample())).unwrap();

        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "breakdown",
                "bySource",
                "byType",
                "donut",
                "everySession",
                "footnote",
                "insights",
                "items",
                "lead",
                "model",
                "panel",
                "warning",
                "whenUsed",
                "windows"
            ]
        );
        assert_eq!(
            value["breakdown"][0],
            json!({
                "category": "core",
                "label": "Claude Code core",
                "tokens": 1000,
                "amount": "1k",
                "percent": "50%",
                "items": [],
                "note": CORE_NOTE,
            })
        );
        assert_eq!(
            value["donut"][0],
            json!({
                "category": "core",
                "label": "Claude Code core",
                "amount": "1k",
                "percent": "50%",
                "start": 0.0,
                "sweep": 0.5,
            })
        );
        assert_eq!(value["model"], DEFAULT_MODEL);
    }

    #[test]
    fn the_demo_world_shows_its_problems_its_stale_note_and_its_fine_descriptions() {
        let dir = temp_config_dir();
        let demo = seed(dir.path()).unwrap();
        let state = listed_environment(
            demo.paths(),
            Selection {
                profile: demo.default_profile().dir().to_path_buf(),
                project: Some(demo.northwind()),
            },
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let overview = state.with_scan(demo.paths(), 16_000, |environment, scan, _| {
            build(&environment, scan, demo.paths().home(), now)
        });

        assert_eq!(
            overview
                .insights
                .iter()
                .map(|insight| (insight.kind, insight.tone))
                .collect::<Vec<_>>(),
            [
                (InsightKind::Problem, InsightTone::Attention),
                (InsightKind::Problem, InsightTone::Attention),
                (InsightKind::StaleMemory, InsightTone::Info),
                (InsightKind::ContextHooks, InsightTone::Info),
                (InsightKind::Descriptions, InsightTone::Fine),
                (InsightKind::Descriptions, InsightTone::Fine),
                (InsightKind::Descriptions, InsightTone::Fine),
            ]
        );
        assert_eq!(
            overview.insights[2].text,
            "1 memory note hasn’t changed in 60 days."
        );
        assert_eq!(
            overview.insights[3].text,
            "2 hooks add their output to every session. What they print isn’t in the estimate."
        );
        assert_eq!(
            overview.insights[3]
                .links
                .iter()
                .map(|link| link.label.as_str())
                .collect::<Vec<_>>(),
            ["PostToolUse · Edit|Write", "SessionStart"]
        );
        assert_eq!(
            overview.insights[4..]
                .iter()
                .map(|insight| insight.key.as_str())
                .collect::<Vec<_>>(),
            [
                "descriptions:skill",
                "descriptions:agent",
                "descriptions:command"
            ]
        );
    }
}
