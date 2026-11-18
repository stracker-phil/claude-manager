//! The sidebar's context panel below the donut: the share of the window a session gets in the donut's center, a
//! bar for that window split by category, and the model.

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{Category, Totals, compact, window_percent};
use crate::environment::Measure;

/// What the center says under the share of the window.
const CENTER_CAPTION: &str = "before you type";

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ContextPanel {
    /// The every-session total as a share of the window: `2.6%`.
    pub percent: String,
    pub caption: String,
    /// The window a session gets.
    pub bars: Vec<WindowBar>,
    /// Where the window comes from, for its tooltip.
    pub window_note: String,
    /// `Model: claude-opus-5-5 · last session`, `Model setting: opus`.
    pub model_line: String,
}

/// How much of one context window a new session fills, by category.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct WindowBar {
    /// `200k context`.
    pub label: String,
    /// `13% used`.
    pub used: String,
    /// Every category with tokens, in list order; together at most the whole bar.
    pub segments: Vec<BarSegment>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct BarSegment {
    pub category: Category,
    /// Of the window, 0 to 1.
    pub share: f64,
}

/// The panel for `totals` with the window and model `measure` found.
pub fn context_panel(totals: &Totals, measure: &Measure) -> ContextPanel {
    ContextPanel {
        percent: window_percent(totals.every_session, measure.window),
        caption: CENTER_CAPTION.into(),
        bars: vec![bar(totals, measure.window)],
        window_note: measure.window_note(),
        model_line: measure.model_line(),
    }
}

fn bar(totals: &Totals, window: u32) -> WindowBar {
    let mut left = 1.0_f64;
    let segments = totals
        .categories
        .iter()
        .filter(|category| category.tokens > 0)
        .map(|category| {
            let share = (f64::from(category.tokens) / f64::from(window)).min(left);
            left -= share;
            BarSegment {
                category: category.category,
                share,
            }
        })
        .collect();
    WindowBar {
        label: format!("{} context", compact(window)),
        used: format!("{} used", window_percent(totals.every_session, window)),
        segments,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::cost::{Budget, Cost, totals};
    use crate::scan::ItemType;
    use crate::sessions::Observed;

    /// 16k core and 4k of context files: 20k every session.
    fn twenty_thousand() -> Totals {
        totals([(ItemType::ClaudeMd, Cost::every_session(4_000))], 16_000)
    }

    /// The measure of a settings-only environment with the `model` setting and the 200k default window.
    fn measure(model_setting: Option<&str>) -> Measure {
        Measure::new(model_setting, None, &Budget::from(16_000))
    }

    fn observed(large_window: bool) -> Observed {
        Observed {
            model: "claude-opus-5-5".into(),
            large_window,
            start_tokens: None,
            started: None,
            core_tokens: None,
        }
    }

    fn shares(bar: &WindowBar) -> Vec<(Category, f64)> {
        bar.segments
            .iter()
            .map(|segment| (segment.category, segment.share))
            .collect()
    }

    fn assert_shares(bar: &WindowBar, expected: &[(Category, f64)]) {
        let found = shares(bar);
        assert_eq!(found.len(), expected.len(), "{found:?}");
        for ((category, share), (want_category, want_share)) in found.iter().zip(expected) {
            assert_eq!(category, want_category);
            assert!((share - want_share).abs() < 1e-9, "{category:?} {share}");
        }
    }

    #[test]
    fn the_panel_has_one_bar_for_the_window_the_session_gets() {
        let small = context_panel(&twenty_thousand(), &measure(None));
        let large = context_panel(&twenty_thousand(), &measure(Some("opus[1m]")));

        assert_eq!(
            small
                .bars
                .iter()
                .map(|bar| (bar.label.as_str(), bar.used.as_str()))
                .collect::<Vec<_>>(),
            [("200k context", "10% used")]
        );
        assert_eq!(
            large
                .bars
                .iter()
                .map(|bar| (bar.label.as_str(), bar.used.as_str()))
                .collect::<Vec<_>>(),
            [("1M context", "2% used")]
        );
    }

    #[test]
    fn the_center_share_is_of_the_window_the_session_gets() {
        for (measure, expected) in [
            (measure(None), "10%"),
            (measure(Some("opus")), "10%"),
            (measure(Some("sonnet[1m]")), "2%"),
            (
                Measure::new(None, Some(&observed(true)), &Budget::from(16_000)),
                "2%",
            ),
            (
                Measure::new(None, Some(&observed(false)), &Budget::from(16_000)),
                "10%",
            ),
        ] {
            let panel = context_panel(&twenty_thousand(), &measure);

            assert_eq!(panel.percent, expected, "{:?}", measure.window_from);
        }
    }

    #[test]
    fn the_center_says_before_you_type() {
        let panel = context_panel(&twenty_thousand(), &measure(None));

        assert_eq!(panel.caption, "before you type");
    }

    #[test]
    fn the_bar_has_a_segment_for_each_category_with_tokens_in_list_order() {
        let totals = totals(
            [
                (ItemType::McpServer, Cost::every_session(50)),
                (ItemType::ClaudeMd, Cost::every_session(100)),
            ],
            0,
        );

        let panel = context_panel(&totals, &measure(None));

        assert_shares(
            &panel.bars[0],
            &[(Category::ContextFiles, 0.0005), (Category::Mcp, 0.00025)],
        );
    }

    #[test]
    fn the_core_leads_the_segments_and_each_share_is_of_the_window() {
        let small = context_panel(&twenty_thousand(), &measure(None));
        let large = context_panel(&twenty_thousand(), &measure(Some("opus[1m]")));

        assert_shares(
            &small.bars[0],
            &[(Category::Core, 0.08), (Category::ContextFiles, 0.02)],
        );
        assert_shares(
            &large.bars[0],
            &[(Category::Core, 0.016), (Category::ContextFiles, 0.004)],
        );
    }

    #[test]
    fn nothing_loaded_leaves_the_bar_without_segments() {
        let panel = context_panel(&totals([], 0), &measure(None));

        assert_eq!(panel.percent, "0%");
        assert_eq!(panel.bars.len(), 1);
        assert!(panel.bars[0].segments.is_empty());
        assert_eq!(panel.bars[0].used, "0% used");
    }

    #[test]
    fn segments_never_add_up_to_more_than_the_whole_bar() {
        let overfull = totals(
            [(ItemType::McpServer, Cost::every_session(50_000))],
            300_000,
        );

        let panel = context_panel(&overfull, &measure(None));

        let bar = &panel.bars[0];
        assert_eq!(bar.used, "175% used");
        assert_shares(bar, &[(Category::Core, 1.0), (Category::Mcp, 0.0)]);
        let total: f64 = bar.segments.iter().map(|segment| segment.share).sum();
        assert!(total <= 1.0 + 1e-9, "{total}");
    }

    #[test]
    fn the_model_line_names_the_last_session_the_model_setting_or_the_default() {
        for (measure, expected) in [
            (
                Measure::new(Some("opus"), Some(&observed(false)), &Budget::from(0)),
                "Model: claude-opus-5-5 · last session",
            ),
            (measure(Some("opus")), "Model setting: opus"),
            (measure(Some("sonnet[1m]")), "Model setting: sonnet[1m]"),
            (measure(None), "Model: Claude Code’s default"),
        ] {
            assert_eq!(
                context_panel(&twenty_thousand(), &measure).model_line,
                expected
            );
        }
    }

    #[test]
    fn the_window_note_says_where_the_window_comes_from() {
        for (measure, expected) in [
            (
                measure(Some("opus[1m]")),
                "The model setting asks for the 1M window.",
            ),
            (
                Measure::new(None, Some(&observed(true)), &Budget::from(0)),
                "A recent session on this model held more than 200k tokens, so it runs with the 1M window.",
            ),
            (
                measure(None),
                "No recent session showed which window the model gets; Settings → Claude Code sets it.",
            ),
        ] {
            assert_eq!(
                context_panel(&twenty_thousand(), &measure).window_note,
                expected
            );
        }
    }

    #[test]
    fn the_panel_serializes_with_the_names_the_page_reads() {
        let panel = context_panel(&totals([], 0), &measure(Some("opus")));

        assert_eq!(
            serde_json::to_value(&panel).unwrap(),
            json!({
                "percent": "0%",
                "caption": "before you type",
                "bars": [
                    { "label": "200k context", "used": "0% used", "segments": [] },
                ],
                "windowNote": "No recent session showed which window the model gets; Settings → Claude Code sets it.",
                "modelLine": "Model setting: opus",
            })
        );
    }

    #[test]
    fn a_segment_serializes_its_category_and_share() {
        let panel = context_panel(
            &totals([(ItemType::Skill, Cost::every_session(2_000))], 0),
            &measure(None),
        );

        assert_eq!(
            serde_json::to_value(&panel.bars[0].segments).unwrap(),
            json!([{ "category": "skills", "share": 0.01 }])
        );
    }
}
