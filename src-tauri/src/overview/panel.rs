//! The sidebar's context panel below the donut: the share of the primary window in the donut's center, one bar
//! per context window split by category, and the model setting that picks the window.

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{Category, Totals, compact, primary_window, window_percent};

/// What the center says under the share of the primary window.
const CENTER_CAPTION: &str = "before you type";
/// The model line without a `model` setting.
const MODEL_UNSET: &str = "default";

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ContextPanel {
    /// The every-session total as a share of the primary window: `2.6%`.
    pub percent: String,
    pub caption: String,
    /// The windows Settings shows: the primary one first, then the others, smallest first.
    pub bars: Vec<WindowBar>,
    /// `Model setting: opus`, `Model setting: default`.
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

/// The panel for `totals` under the `model` setting that wins; the center measures the primary window even when
/// Settings hides its bar.
pub fn context_panel(totals: &Totals, model: Option<&str>) -> ContextPanel {
    let primary = primary_window(model);
    let shown = || totals.windows.iter().map(|share| share.window);
    let windows = shown()
        .filter(|window| *window == primary)
        .chain(shown().filter(|window| *window != primary));
    ContextPanel {
        percent: window_percent(totals.every_session, primary),
        caption: CENTER_CAPTION.into(),
        bars: windows.map(|window| bar(totals, window)).collect(),
        model_line: format!("Model setting: {}", model.unwrap_or(MODEL_UNSET)),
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

    /// 16k core and 4k of context files: 20k every session.
    fn twenty_thousand() -> Totals {
        totals([(ItemType::ClaudeMd, Cost::every_session(4_000))], 16_000)
    }

    fn labels(panel: &ContextPanel) -> Vec<(&str, &str)> {
        panel
            .bars
            .iter()
            .map(|bar| (bar.label.as_str(), bar.used.as_str()))
            .collect()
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
    fn the_center_share_uses_the_200k_window_without_a_1m_model() {
        for model in [None, Some("opus"), Some("claude-sonnet-4-5")] {
            let panel = context_panel(&twenty_thousand(), model);

            assert_eq!(panel.percent, "10%", "{model:?}");
        }
    }

    #[test]
    fn the_center_share_uses_the_1m_window_for_a_1m_model() {
        let panel = context_panel(&twenty_thousand(), Some("sonnet[1m]"));

        assert_eq!(panel.percent, "2%");
    }

    #[test]
    fn the_center_says_before_you_type() {
        let panel = context_panel(&twenty_thousand(), None);

        assert_eq!(panel.caption, "before you type");
    }

    #[test]
    fn the_bars_list_the_200k_window_first_without_a_1m_model() {
        let panel = context_panel(&twenty_thousand(), None);

        assert_eq!(
            labels(&panel),
            [("200k context", "10% used"), ("1M context", "2% used")]
        );
    }

    #[test]
    fn a_1m_model_puts_the_1m_bar_first() {
        let panel = context_panel(&twenty_thousand(), Some("opus[1m]"));

        assert_eq!(
            labels(&panel),
            [("1M context", "2% used"), ("200k context", "10% used")]
        );
    }

    #[test]
    fn a_bar_has_a_segment_for_each_category_with_tokens_in_list_order() {
        let totals = totals(
            [
                (ItemType::McpServer, Cost::every_session(50)),
                (ItemType::ClaudeMd, Cost::every_session(100)),
            ],
            0,
        );

        let panel = context_panel(&totals, None);

        assert_shares(
            &panel.bars[0],
            &[(Category::ContextFiles, 0.0005), (Category::Mcp, 0.00025)],
        );
        assert_shares(
            &panel.bars[1],
            &[(Category::ContextFiles, 0.0001), (Category::Mcp, 0.00005)],
        );
    }

    #[test]
    fn the_core_leads_the_segments_and_each_share_is_of_its_window() {
        let panel = context_panel(&twenty_thousand(), None);

        assert_shares(
            &panel.bars[0],
            &[(Category::Core, 0.08), (Category::ContextFiles, 0.02)],
        );
        assert_shares(
            &panel.bars[1],
            &[(Category::Core, 0.016), (Category::ContextFiles, 0.004)],
        );
    }

    fn shown(windows: &[u32]) -> Totals {
        twenty_thousand().within(&Budget {
            core_tokens: 16_000,
            warn_above: 30_000,
            windows: windows.to_vec(),
        })
    }

    #[test]
    fn only_the_shown_windows_get_a_bar() {
        let only_large = context_panel(&shown(&[1_000_000]), None);
        let only_small = context_panel(&shown(&[200_000]), Some("sonnet[1m]"));

        assert_eq!(labels(&only_large), [("1M context", "2% used")]);
        assert_eq!(labels(&only_small), [("200k context", "10% used")]);
    }

    #[test]
    fn the_center_measures_the_primary_window_even_when_its_bar_is_hidden() {
        let small_hidden = context_panel(&shown(&[1_000_000]), None);
        let large_hidden = context_panel(&shown(&[200_000]), Some("opus[1m]"));

        assert_eq!(small_hidden.percent, "10%");
        assert_eq!(large_hidden.percent, "2%");
    }

    #[test]
    fn the_primary_bar_comes_first_among_the_shown_ones() {
        let panel = context_panel(&shown(&[200_000, 1_000_000]), Some("opus[1m]"));

        assert_eq!(
            labels(&panel),
            [("1M context", "2% used"), ("200k context", "10% used")]
        );
    }

    #[test]
    fn nothing_loaded_leaves_the_bars_without_segments() {
        let panel = context_panel(&totals([], 0), None);

        assert_eq!(panel.percent, "0%");
        assert!(panel.bars.iter().all(|bar| bar.segments.is_empty()));
        assert_eq!(
            labels(&panel),
            [("200k context", "0% used"), ("1M context", "0% used")]
        );
    }

    #[test]
    fn segments_never_add_up_to_more_than_the_whole_bar() {
        let overfull = totals(
            [(ItemType::McpServer, Cost::every_session(50_000))],
            300_000,
        );

        let panel = context_panel(&overfull, None);

        let small = &panel.bars[0];
        assert_eq!(small.used, "175% used");
        assert_shares(small, &[(Category::Core, 1.0), (Category::Mcp, 0.0)]);
        let total: f64 = small.segments.iter().map(|segment| segment.share).sum();
        assert!(total <= 1.0 + 1e-9, "{total}");
        assert_shares(
            &panel.bars[1],
            &[(Category::Core, 0.3), (Category::Mcp, 0.05)],
        );
    }

    #[test]
    fn the_model_line_names_the_model_setting_or_the_default() {
        for (model, expected) in [
            (Some("opus"), "Model setting: opus"),
            (Some("sonnet[1m]"), "Model setting: sonnet[1m]"),
            (None, "Model setting: default"),
        ] {
            assert_eq!(
                context_panel(&twenty_thousand(), model).model_line,
                expected,
                "{model:?}"
            );
        }
    }

    #[test]
    fn the_panel_serializes_with_the_names_the_page_reads() {
        let panel = context_panel(&totals([], 0), Some("opus"));

        assert_eq!(
            serde_json::to_value(&panel).unwrap(),
            json!({
                "percent": "0%",
                "caption": "before you type",
                "bars": [
                    { "label": "200k context", "used": "0% used", "segments": [] },
                    { "label": "1M context", "used": "0% used", "segments": [] },
                ],
                "modelLine": "Model setting: opus",
            })
        );
    }

    #[test]
    fn a_segment_serializes_its_category_and_share() {
        let panel = context_panel(
            &totals([(ItemType::Skill, Cost::every_session(2_000))], 0),
            None,
        );

        assert_eq!(
            serde_json::to_value(&panel.bars[0].segments).unwrap(),
            json!([{ "category": "skills", "share": 0.01 }])
        );
    }
}
