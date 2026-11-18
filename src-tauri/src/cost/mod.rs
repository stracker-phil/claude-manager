//! What an item costs in context, estimated locally (ADR 0016): characters per token, tuned per content kind.
//! *Every session* is what loads into each new session; *when used* is what loads only when Claude or the owner
//! uses the item. Pure functions: the environment hands in items and settings, nothing here reads files.

mod budget;
mod item;
mod totals;

use serde::Serialize;
use ts_rs::TS;

use crate::scan::ItemType;

pub use budget::Budget;
pub use item::{
    CostContext, MAX_LISTED_DESCRIPTION, imports_tokens, item_cost, listed_description,
};
pub use totals::{
    CATEGORIES, CONTEXT_WINDOWS, Category, CategoryTotal, Totals, WARNING_TOKENS, WindowShare,
    category_of, totals, window_percent,
};

/// Prose (Markdown, descriptions) packs more characters into a token than JSON or command lines.
const PROSE_CHARS_PER_TOKEN: f64 = 3.6;
const STRUCTURED_CHARS_PER_TOKEN: f64 = 3.0;

/// What a text is, for the characters-per-token ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    /// Markdown, plain text, descriptions.
    Prose,
    /// JSON, command lines, tool names.
    Structured,
}

impl ContentKind {
    fn chars_per_token(self) -> f64 {
        match self {
            ContentKind::Prose => PROSE_CHARS_PER_TOKEN,
            ContentKind::Structured => STRUCTURED_CHARS_PER_TOKEN,
        }
    }
}

/// The estimated tokens of `text`: none for blank text, else at least one.
pub fn estimate(text: &str, kind: ContentKind) -> u32 {
    if text.trim().is_empty() {
        return 0;
    }
    let chars = text.chars().count() as f64;
    ((chars / kind.chars_per_token()).round() as u32).max(1)
}

/// An item's estimated tokens.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    /// Loaded into every new session.
    pub every_session: u32,
    /// Loaded only when the item is used: a skill's body, an agent's prompt, a rule for matching files.
    pub when_used: u32,
}

impl Cost {
    pub fn every_session(tokens: u32) -> Self {
        Self {
            every_session: tokens,
            when_used: 0,
        }
    }

    pub fn when_used(tokens: u32) -> Self {
        Self {
            every_session: 0,
            when_used: tokens,
        }
    }
}

/// What a when-used cost is called. An agent runs as a subagent, so its prompt fills its own context, not the
/// session's.
pub fn when_used_words(item_type: ItemType) -> &'static str {
    if item_type == ItemType::Agent {
        IN_OWN_CONTEXT
    } else {
        WHEN_USED
    }
}

const WHEN_USED: &str = "when used";
const IN_OWN_CONTEXT: &str = "in its own context";

/// What the when-used cost of the items in one file is called: an agent's file says where its prompt runs.
pub fn file_when_used_words(item_types: impl IntoIterator<Item = ItemType>) -> &'static str {
    let mut types = item_types.into_iter();
    match (types.next(), types.next()) {
        (Some(only), None) => when_used_words(only),
        _ => WHEN_USED,
    }
}

/// A token count as the app shows it, marked as an estimate: `≈ 840`, `≈ 9.9k`, `≈ 18k`, `≈ 1.2M`.
pub fn format_tokens(tokens: u32) -> String {
    format!("≈ {}", compact(tokens))
}

/// `840`, `9.9k`, `18k`, `200k`, `1M`: one decimal below ten of a unit, none above, no trailing `.0`.
pub fn compact(count: u32) -> String {
    let (value, unit) = match count {
        0..1_000 => return count.to_string(),
        // From here on it would round to `1000k`.
        1_000..999_500 => (f64::from(count) / 1_000.0, "k"),
        _ => (f64::from(count) / 1_000_000.0, "M"),
    };
    let rounded = if value < 10.0 {
        (value * 10.0).round() / 10.0
    } else {
        value.round()
    };
    let text = format!("{rounded:.1}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    format!("{text}{unit}")
}

/// `440 B`, `2.9 KB`, `1.2 MB`, in the decimal units Finder uses; a size that rounds to 1000 KB reads in MB.
pub fn format_size(bytes: u64) -> String {
    if bytes < 1_000 {
        return format!("{bytes} B");
    }
    let kilobytes = (bytes as f64 / 100.0).round() / 10.0;
    if kilobytes < 1_000.0 {
        format!("{kilobytes:.1} KB")
    } else {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_decimal_units() {
        for (bytes, expected) in [
            (0, "0 B"),
            (440, "440 B"),
            (999, "999 B"),
            (1_000, "1.0 KB"),
            (2_900, "2.9 KB"),
            (999_949, "999.9 KB"),
            (999_999, "1.0 MB"),
            (1_200_000, "1.2 MB"),
        ] {
            assert_eq!(format_size(bytes), expected, "{bytes}");
        }
    }

    #[test]
    fn an_agents_when_used_cost_is_in_its_own_context_and_every_other_types_is_when_used() {
        for (item_type, expected) in [
            (ItemType::Agent, "in its own context"),
            (ItemType::Skill, "when used"),
            (ItemType::Command, "when used"),
            (ItemType::ClaudeMd, "when used"),
            (ItemType::Rule, "when used"),
        ] {
            assert_eq!(when_used_words(item_type), expected, "{item_type:?}");
        }
    }

    #[test]
    fn a_file_says_in_its_own_context_only_when_its_one_item_is_an_agent() {
        assert_eq!(
            file_when_used_words([ItemType::Agent]),
            "in its own context"
        );
        for types in [
            vec![ItemType::Skill],
            vec![],
            vec![ItemType::Agent, ItemType::Agent],
            vec![ItemType::Agent, ItemType::Hook],
        ] {
            assert_eq!(
                file_when_used_words(types.clone()),
                "when used",
                "{types:?}"
            );
        }
    }

    #[test]
    fn blank_text_costs_nothing() {
        for text in ["", " ", "\n\t  \n"] {
            for kind in [ContentKind::Prose, ContentKind::Structured] {
                assert_eq!(estimate(text, kind), 0, "{text:?} {kind:?}");
            }
        }
    }

    #[test]
    fn any_text_costs_at_least_one_token() {
        for text in ["a", "ab", "x y"] {
            assert_eq!(estimate(text, ContentKind::Prose), 1, "{text:?}");
        }
    }

    #[test]
    fn prose_packs_36_characters_into_ten_tokens_and_structured_text_30() {
        assert_eq!(estimate(&"a".repeat(36), ContentKind::Prose), 10);
        assert_eq!(estimate(&"a".repeat(30), ContentKind::Structured), 10);
    }

    #[test]
    fn structured_text_costs_more_tokens_than_prose_of_the_same_length() {
        let text = "a".repeat(360);
        assert_eq!(estimate(&text, ContentKind::Prose), 100);
        assert_eq!(estimate(&text, ContentKind::Structured), 120);
    }

    #[test]
    fn estimates_count_characters_not_bytes() {
        assert_eq!(estimate(&"é".repeat(36), ContentKind::Prose), 10);
    }

    #[test]
    fn counts_are_shown_compactly() {
        for (count, expected) in [
            (0, "0"),
            (840, "840"),
            (999, "999"),
            (1_000, "1k"),
            (1_500, "1.5k"),
            (9_940, "9.9k"),
            (9_960, "10k"),
            (18_400, "18k"),
            (200_000, "200k"),
            (999_499, "999k"),
            (999_500, "1M"),
            (1_000_000, "1M"),
            (1_200_000, "1.2M"),
            (12_400_000, "12M"),
        ] {
            assert_eq!(compact(count), expected, "{count}");
        }
    }

    #[test]
    fn token_counts_are_marked_as_estimates() {
        for (tokens, expected) in [(0, "≈ 0"), (840, "≈ 840"), (1_200_000, "≈ 1.2M")] {
            assert_eq!(format_tokens(tokens), expected, "{tokens}");
        }
    }

    #[test]
    fn a_cost_serializes_with_camel_case_fields() {
        assert_eq!(
            serde_json::to_value(Cost {
                every_session: 3,
                when_used: 4
            })
            .unwrap(),
            serde_json::json!({ "everySession": 3, "whenUsed": 4 })
        );
    }

    #[test]
    fn a_cost_constructor_fills_only_its_side() {
        assert_eq!(
            Cost::every_session(7),
            Cost {
                every_session: 7,
                when_used: 0
            }
        );
        assert_eq!(
            Cost::when_used(7),
            Cost {
                every_session: 0,
                when_used: 7
            }
        );
    }
}
