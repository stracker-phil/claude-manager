//! An environment's totals: every-session and when-used tokens with Claude Code's own core share, by category
//! (as Claude Code's `/context` groups them), and as shares of the context windows.

use serde::Serialize;
use ts_rs::TS;

use super::{Budget, Cost, compact, format_tokens};
use crate::scan::ItemType;

/// The context windows Claude models offer, smallest first.
pub const CONTEXT_WINDOWS: [u32; 2] = [200_000, 1_000_000];

/// Every-session total above which a session is flagged, unless Settings → Claude Code sets another.
pub const WARNING_TOKENS: u32 = 30_000;

/// How Claude Code marks a model that runs with the 1M window: `sonnet[1m]`.
const EXTENDED_CONTEXT_SUFFIX: &str = "[1m]";

/// The window a session most likely gets: the largest for a `[1m]` model, else the smallest.
pub fn primary_window(model: Option<&str>) -> u32 {
    if model.is_some_and(|model| model.ends_with(EXTENDED_CONTEXT_SUFFIX)) {
        CONTEXT_WINDOWS[CONTEXT_WINDOWS.len() - 1]
    } else {
        CONTEXT_WINDOWS[0]
    }
}

/// `2.6%`, `31%`: `tokens` as a share of `window`, one decimal below ten percent.
pub fn window_percent(tokens: u32, window: u32) -> String {
    let percent = f64::from(tokens) / f64::from(window) * 100.0;
    let shown = if tokens > 0 && percent < 0.1 {
        "<0.1".to_string()
    } else if percent < 10.0 {
        let text = format!("{percent:.1}");
        text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
    } else {
        format!("{}", percent.round())
    };
    format!("{shown}%")
}

/// `2.6% of context`, `31% of context`: the share of the primary window.
fn context_share(tokens: u32, window: u32) -> String {
    format!("{} of context", window_percent(tokens, window))
}

/// What the every-session tokens are spent on.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Category {
    /// Claude Code's system prompt and built-in tools; a fixed share from Settings.
    Core,
    /// CLAUDE.md files and rules.
    ContextFiles,
    Memory,
    /// Skills and commands.
    Skills,
    Agents,
    OutputStyle,
    Mcp,
}

/// Every category, in the order the app lists them, which is also declaration order: `category as usize` indexes it.
pub const CATEGORIES: [Category; 7] = [
    Category::Core,
    Category::ContextFiles,
    Category::Memory,
    Category::Skills,
    Category::Agents,
    Category::OutputStyle,
    Category::Mcp,
];

const _: () = {
    let mut index = 0;
    while index < CATEGORIES.len() {
        assert!(CATEGORIES[index] as usize == index);
        index += 1;
    }
};

/// What the core category holds, said beside it in the overview and the session preview.
pub const CORE_NOTE: &str =
    "Claude Code’s system prompt and built-in tools; its size is set in Settings";

impl Category {
    /// The words of Claude Code's `/context`.
    pub fn label(self) -> &'static str {
        match self {
            Category::Core => "Claude Code core",
            Category::ContextFiles => "Context files",
            Category::Memory => "Memory",
            Category::Skills => "Skills & commands",
            Category::Agents => "Custom agents",
            Category::OutputStyle => "Output style",
            Category::Mcp => "MCP tools",
        }
    }
}

/// The category an item type counts towards; hooks and settings files cost nothing in context.
pub fn category_of(item_type: ItemType) -> Option<Category> {
    match item_type {
        ItemType::ClaudeMd | ItemType::Rule => Some(Category::ContextFiles),
        ItemType::MemoryNote => Some(Category::Memory),
        ItemType::Skill | ItemType::Command => Some(Category::Skills),
        ItemType::Agent => Some(Category::Agents),
        ItemType::OutputStyle => Some(Category::OutputStyle),
        ItemType::McpServer => Some(Category::Mcp),
        ItemType::Hook | ItemType::Settings => None,
    }
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct CategoryTotal {
    pub category: Category,
    pub label: String,
    /// Every-session tokens.
    pub tokens: u32,
}

/// The every-session total as a share of one context window.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct WindowShare {
    pub window: u32,
    /// `200k`, `1M`.
    pub label: String,
    /// 0 to 1 (more when the total doesn't fit).
    pub share: f64,
    /// `9%`, `<1%`.
    pub percent: String,
}

/// Always estimates: the page marks them with ≈.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    /// What a new session starts with, the core share included.
    pub every_session: u32,
    pub when_used: u32,
    pub core: u32,
    /// `every_session` as the app shows it: `≈ 18k`.
    pub label: String,
    /// Every category in list order, the core first; categories at 0 stay.
    pub categories: Vec<CategoryTotal>,
    pub windows: Vec<WindowShare>,
    /// The share of the primary window: `2.6% of context` (`for_model` picks the window; the smallest until then).
    pub context: String,
    pub warning: bool,
    /// The threshold `warning` compares with.
    #[serde(skip)]
    #[ts(skip)]
    pub warn_above: u32,
}

impl Totals {
    /// The totals measured against the owner's threshold and with bars for the windows `budget` shows.
    pub fn within(self, budget: &Budget) -> Self {
        Self {
            windows: budget
                .windows
                .iter()
                .map(|window| window_share(self.every_session, *window))
                .collect(),
            warning: self.every_session > budget.warn_above,
            warn_above: budget.warn_above,
            ..self
        }
    }

    /// The totals with `context` as a share of the window `model` most likely gets.
    pub fn for_model(self, model: Option<&str>) -> Self {
        Self {
            context: context_share(self.every_session, primary_window(model)),
            ..self
        }
    }
}

/// The totals of the items that load (their type and cost) plus Claude Code's `core` tokens.
pub fn totals(loaded: impl IntoIterator<Item = (ItemType, Cost)>, core: u32) -> Totals {
    let mut by_category = [0u32; CATEGORIES.len()];
    by_category[Category::Core as usize] = core;
    let mut when_used = 0u32;
    for (item_type, cost) in loaded {
        when_used = when_used.saturating_add(cost.when_used);
        if let Some(category) = category_of(item_type) {
            let tokens = &mut by_category[category as usize];
            *tokens = tokens.saturating_add(cost.every_session);
        }
    }
    let every_session = by_category
        .iter()
        .fold(0u32, |sum, tokens| sum.saturating_add(*tokens));
    Totals {
        every_session,
        when_used,
        core,
        label: format_tokens(every_session),
        categories: CATEGORIES
            .iter()
            .zip(by_category)
            .map(|(category, tokens)| CategoryTotal {
                category: *category,
                label: category.label().into(),
                tokens,
            })
            .collect(),
        windows: CONTEXT_WINDOWS
            .iter()
            .map(|window| window_share(every_session, *window))
            .collect(),
        context: context_share(every_session, CONTEXT_WINDOWS[0]),
        warning: every_session > WARNING_TOKENS,
        warn_above: WARNING_TOKENS,
    }
}

fn window_share(tokens: u32, window: u32) -> WindowShare {
    let share = f64::from(tokens) / f64::from(window);
    let percent = share * 100.0;
    WindowShare {
        window,
        label: compact(window),
        share,
        percent: if tokens > 0 && percent < 1.0 {
            "<1%".into()
        } else {
            format!("{}%", percent.round())
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn category_tokens(totals: &Totals) -> Vec<(Category, u32)> {
        totals
            .categories
            .iter()
            .map(|c| (c.category, c.tokens))
            .collect()
    }

    fn percents(totals: &Totals) -> Vec<(u32, &str, &str)> {
        totals
            .windows
            .iter()
            .map(|w| (w.window, w.label.as_str(), w.percent.as_str()))
            .collect()
    }

    #[test]
    fn item_types_count_towards_the_categories_of_the_context_breakdown() {
        for (item_type, expected) in [
            (ItemType::ClaudeMd, Some(Category::ContextFiles)),
            (ItemType::Rule, Some(Category::ContextFiles)),
            (ItemType::MemoryNote, Some(Category::Memory)),
            (ItemType::Skill, Some(Category::Skills)),
            (ItemType::Command, Some(Category::Skills)),
            (ItemType::Agent, Some(Category::Agents)),
            (ItemType::OutputStyle, Some(Category::OutputStyle)),
            (ItemType::McpServer, Some(Category::Mcp)),
            (ItemType::Hook, None),
            (ItemType::Settings, None),
        ] {
            assert_eq!(category_of(item_type), expected, "{item_type:?}");
        }
    }

    #[test]
    fn categories_are_listed_in_a_fixed_order_with_zeros_kept() {
        let totals = totals([], 0);

        assert_eq!(
            category_tokens(&totals),
            vec![
                (Category::Core, 0),
                (Category::ContextFiles, 0),
                (Category::Memory, 0),
                (Category::Skills, 0),
                (Category::Agents, 0),
                (Category::OutputStyle, 0),
                (Category::Mcp, 0),
            ]
        );
        assert_eq!(
            totals
                .categories
                .iter()
                .map(|c| c.label.as_str())
                .collect::<Vec<_>>(),
            [
                "Claude Code core",
                "Context files",
                "Memory",
                "Skills & commands",
                "Custom agents",
                "Output style",
                "MCP tools"
            ]
        );
    }

    #[test]
    fn the_core_share_is_part_of_the_every_session_total() {
        let totals = totals([(ItemType::ClaudeMd, Cost::every_session(100))], 16_000);

        assert_eq!(totals.core, 16_000);
        assert_eq!(totals.every_session, 16_100);
        assert_eq!(totals.label, "≈ 16k");
        assert_eq!(totals.categories[0].tokens, 16_000);
    }

    #[test]
    fn every_session_tokens_add_up_per_category() {
        let totals = totals(
            [
                (ItemType::ClaudeMd, Cost::every_session(100)),
                (ItemType::Rule, Cost::every_session(20)),
                (ItemType::Skill, Cost::every_session(10)),
                (ItemType::Command, Cost::every_session(5)),
                (ItemType::McpServer, Cost::every_session(7)),
            ],
            1_000,
        );

        assert_eq!(
            category_tokens(&totals),
            vec![
                (Category::Core, 1_000),
                (Category::ContextFiles, 120),
                (Category::Memory, 0),
                (Category::Skills, 15),
                (Category::Agents, 0),
                (Category::OutputStyle, 0),
                (Category::Mcp, 7),
            ]
        );
        assert_eq!(totals.every_session, 1_142);
    }

    #[test]
    fn when_used_tokens_are_summed_apart_from_the_every_session_total() {
        let totals = totals(
            [
                (
                    ItemType::Skill,
                    Cost {
                        every_session: 10,
                        when_used: 500,
                    },
                ),
                (
                    ItemType::Agent,
                    Cost {
                        every_session: 4,
                        when_used: 300,
                    },
                ),
                (ItemType::Rule, Cost::when_used(40)),
            ],
            0,
        );

        assert_eq!(totals.when_used, 840);
        assert_eq!(totals.every_session, 14);
    }

    #[test]
    fn items_without_a_category_add_nothing_to_the_every_session_total() {
        let totals = totals(
            [
                (ItemType::Hook, Cost::every_session(999)),
                (ItemType::Settings, Cost::every_session(999)),
            ],
            50,
        );

        assert_eq!(totals.every_session, 50);
    }

    #[test]
    fn the_totals_are_shares_of_the_200k_and_1m_windows() {
        let totals = totals([(ItemType::ClaudeMd, Cost::every_session(2_000))], 16_000);

        assert_eq!(
            percents(&totals),
            vec![(200_000, "200k", "9%"), (1_000_000, "1M", "2%")]
        );
        assert!((totals.windows[0].share - 0.09).abs() < 1e-9);
        assert!((totals.windows[1].share - 0.018).abs() < 1e-9);
    }

    #[test]
    fn a_share_below_one_percent_reads_as_less_than_one() {
        for tokens in [1, 1_999] {
            let totals = totals([], tokens);
            assert_eq!(percents(&totals)[0].2, "<1%", "{tokens}");
        }
    }

    #[test]
    fn nothing_loaded_is_zero_percent() {
        let totals = totals([], 0);

        assert_eq!(totals.label, "≈ 0");
        assert_eq!(
            percents(&totals),
            vec![(200_000, "200k", "0%"), (1_000_000, "1M", "0%")]
        );
    }

    #[test]
    fn a_total_that_does_not_fit_the_window_shows_more_than_a_hundred_percent() {
        let totals = totals([], 300_000);

        assert_eq!(percents(&totals)[0].2, "150%");
        assert!((totals.windows[0].share - 1.5).abs() < 1e-9);
    }

    #[test]
    fn totals_serialize_with_camel_case_fields_for_the_page() {
        let value = serde_json::to_value(totals([], 0)).unwrap();

        assert_eq!(
            value,
            json!({
                "everySession": 0,
                "whenUsed": 0,
                "core": 0,
                "label": "≈ 0",
                "categories": [
                    { "category": "core", "label": "Claude Code core", "tokens": 0 },
                    { "category": "contextFiles", "label": "Context files", "tokens": 0 },
                    { "category": "memory", "label": "Memory", "tokens": 0 },
                    { "category": "skills", "label": "Skills & commands", "tokens": 0 },
                    { "category": "agents", "label": "Custom agents", "tokens": 0 },
                    { "category": "outputStyle", "label": "Output style", "tokens": 0 },
                    { "category": "mcp", "label": "MCP tools", "tokens": 0 },
                ],
                "windows": [
                    { "window": 200000, "label": "200k", "share": 0.0, "percent": "0%" },
                    { "window": 1000000, "label": "1M", "share": 0.0, "percent": "0%" },
                ],
                "context": "0% of context",
                "warning": false,
            })
        );
    }

    #[test]
    fn the_primary_window_is_the_1m_one_only_for_a_1m_model() {
        for (model, expected) in [
            (Some("sonnet[1m]"), 1_000_000),
            (Some("opus"), 200_000),
            (Some("claude-sonnet-4-5"), 200_000),
            (None, 200_000),
        ] {
            assert_eq!(primary_window(model), expected, "{model:?}");
        }
    }

    #[test]
    fn the_context_share_shows_one_decimal_below_ten_percent_and_whole_numbers_above() {
        for (tokens, window, expected) in [
            (5_200, 200_000, "2.6% of context"),
            (62_000, 200_000, "31% of context"),
            (0, 200_000, "0% of context"),
            (1, 200_000, "<0.1% of context"),
            (4_000, 200_000, "2% of context"),
            (20_000, 200_000, "10% of context"),
            (20_000, 1_000_000, "2% of context"),
            (300_000, 200_000, "150% of context"),
        ] {
            assert_eq!(
                context_share(tokens, window),
                expected,
                "{tokens} of {window}"
            );
        }
    }

    #[test]
    fn a_window_percent_shows_one_decimal_below_ten_and_less_than_a_tenth_for_a_sliver() {
        for (tokens, window, expected) in [
            (0, 200_000, "0%"),
            (1, 200_000, "<0.1%"),
            (5_200, 200_000, "2.6%"),
            (4_000, 200_000, "2%"),
            (19_999, 200_000, "10%"),
            (62_000, 200_000, "31%"),
            (62_000, 1_000_000, "6.2%"),
            (300_000, 200_000, "150%"),
        ] {
            assert_eq!(
                window_percent(tokens, window),
                expected,
                "{tokens} of {window}"
            );
        }
    }

    #[test]
    fn totals_start_with_the_share_of_the_smaller_window() {
        assert_eq!(totals([], 5_200).context, "2.6% of context");
    }

    #[test]
    fn for_model_recomputes_only_the_context_share_for_the_models_window() {
        let base = totals([], 20_000);

        let extended = base.clone().for_model(Some("sonnet[1m]"));
        let standard = base.clone().for_model(Some("opus"));
        let unset = base.clone().for_model(None);

        assert_eq!(extended.context, "2% of context");
        assert_eq!(standard.context, "10% of context");
        assert_eq!(unset.context, "10% of context");
        assert_eq!(
            Totals {
                context: base.context.clone(),
                ..extended
            },
            base
        );
    }

    #[test]
    fn the_warning_is_set_only_above_the_default_threshold() {
        for (tokens, expected) in [
            (0, false),
            (WARNING_TOKENS - 1, false),
            (WARNING_TOKENS, false),
            (WARNING_TOKENS + 1, true),
            (300_000, true),
        ] {
            assert_eq!(totals([], tokens).warning, expected, "{tokens}");
        }
        assert_eq!(WARNING_TOKENS, 30_000);
        assert_eq!(totals([], 0).warn_above, 30_000);
    }

    fn budget(warn_above: u32, windows: &[u32]) -> Budget {
        Budget {
            core_tokens: 0,
            warn_above,
            windows: windows.to_vec(),
        }
    }

    #[test]
    fn within_keeps_only_the_budgets_windows() {
        let base = totals([], 20_000);

        let only_large = base.clone().within(&budget(30_000, &[1_000_000]));
        let only_small = base.clone().within(&budget(30_000, &[200_000]));
        let both = base.clone().within(&budget(30_000, &[200_000, 1_000_000]));

        assert_eq!(percents(&only_large), vec![(1_000_000, "1M", "2%")]);
        assert_eq!(percents(&only_small), vec![(200_000, "200k", "10%")]);
        assert_eq!(both.windows, base.windows);
    }

    #[test]
    fn within_warns_strictly_above_the_budgets_threshold() {
        for (every_session, warn_above, expected) in [
            (1_999, 2_000, false),
            (2_000, 2_000, false),
            (2_001, 2_000, true),
            (40_000, 50_000, false),
            (40_000, 30_000, true),
        ] {
            let within = totals([], every_session).within(&budget(warn_above, &[200_000]));

            assert_eq!(
                within.warning, expected,
                "{every_session} against {warn_above}"
            );
            assert_eq!(within.warn_above, warn_above);
        }
    }

    #[test]
    fn within_leaves_the_other_figures_alone() {
        let base = totals([(ItemType::ClaudeMd, Cost::every_session(100))], 1_000);

        let within = base.clone().within(&budget(30_000, &[200_000]));

        assert_eq!(
            Totals {
                windows: base.windows.clone(),
                ..within
            },
            base
        );
    }

    #[test]
    fn the_warn_threshold_is_not_sent_to_the_page() {
        let value = serde_json::to_value(totals([], 0).within(&budget(5_000, &[200_000]))).unwrap();

        assert!(value.get("warnAbove").is_none());
        assert!(value.get("warn_above").is_none());
    }

    #[test]
    fn the_warning_counts_the_loaded_items_with_the_core() {
        let totals = totals([(ItemType::ClaudeMd, Cost::every_session(60_000))], 40_001);

        assert!(totals.warning);
    }
}
