//! What a change does to an item's cost: before and after, every session and when used, as the review's footer
//! and the editor state it.

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{Cost, CostContext, compact, format_tokens, item_cost};
use crate::environment::{EnvItem, ItemState};
use crate::scan::{Item, reparse};

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct CostChange {
    pub before: Cost,
    pub after: Cost,
    /// The item loads in this environment, so the change counts towards its totals.
    pub counted: bool,
    /// `Every session ≈ 90 → 110 (+20)`, or that the cost stays the same.
    pub text: String,
}

/// The cost of `item` now and with `text` as its file.
pub fn cost_change(item: &Item, listed: &EnvItem, text: &str, context: &CostContext) -> CostChange {
    let after = item_cost(&reparse(item, text), context);
    change_between(item_cost(item, context), after, listed)
}

/// The cost of `item` now and once it is gone.
pub fn removal_cost(item: &Item, listed: &EnvItem, context: &CostContext) -> CostChange {
    change_between(item_cost(item, context), Cost::default(), listed)
}

/// The cost of `items` now and once they are all gone; counted when any of them loads.
pub fn removal_cost_of_all(items: &[(&Item, &EnvItem)], context: &CostContext) -> CostChange {
    let counted = items
        .iter()
        .any(|(_, listed)| listed.state == ItemState::Active);
    let before = items
        .iter()
        .filter(|(_, listed)| !counted || listed.state == ItemState::Active)
        .map(|(item, _)| item_cost(item, context))
        .fold(Cost::default(), |sum, cost| Cost {
            every_session: sum.every_session + cost.every_session,
            when_used: sum.when_used + cost.when_used,
        });
    CostChange {
        before,
        after: Cost::default(),
        counted,
        text: describe(before, Cost::default()),
    }
}

fn change_between(before: Cost, after: Cost, listed: &EnvItem) -> CostChange {
    CostChange {
        before,
        after,
        counted: listed.state == ItemState::Active,
        text: describe(before, after),
    }
}

fn describe(before: Cost, after: Cost) -> String {
    let parts: Vec<String> = [
        ("Every session", before.every_session, after.every_session),
        ("When used", before.when_used, after.when_used),
    ]
    .into_iter()
    .filter(|(_, from, to)| from != to)
    .map(|(label, from, to)| {
        let delta = i64::from(to) - i64::from(from);
        let sign = if delta > 0 { "+" } else { "−" };
        format!(
            "{label} {} → {} ({sign}{})",
            format_tokens(from),
            compact(to),
            compact(delta.unsigned_abs() as u32)
        )
    })
    .collect();
    if parts.is_empty() {
        "The cost stays the same".into()
    } else {
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::scan::{ItemType, Source};

    /// A text of `tokens` prose tokens (tokens must be a multiple of 5).
    fn prose(tokens: usize) -> String {
        "x".repeat(tokens * 18 / 5)
    }

    fn agent(description: &str, body: &str) -> Item {
        Item {
            description: description.into(),
            body: body.into(),
            ..Item::new(Source::User, ItemType::Agent, "a", "a".into(), "A".into())
        }
    }

    fn agent_file(description: &str, body: &str) -> String {
        format!("---\nname: a\ndescription: {description}\n---\n{body}")
    }

    fn listed(item: &Item, state: ItemState) -> EnvItem {
        EnvItem::new(item, item_cost(item, &CostContext::default()), state, None)
    }

    fn change(item: &Item, text: &str) -> CostChange {
        cost_change(
            item,
            &listed(item, ItemState::Active),
            text,
            &CostContext::default(),
        )
    }

    /// A description that makes the agent's listing line `tokens` tokens: `- a: ` takes 5 characters.
    fn listing(tokens: usize) -> String {
        "d".repeat(tokens * 18 / 5 - 5)
    }

    #[test]
    fn a_longer_listing_costs_more_every_session_and_the_text_says_by_how_much() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(20), &prose(10));

        let change = change(&item, &text);

        assert_eq!(
            change.before,
            Cost {
                every_session: 10,
                when_used: 10
            }
        );
        assert_eq!(
            change.after,
            Cost {
                every_session: 20,
                when_used: 10
            }
        );
        assert_eq!(change.text, "Every session ≈ 10 → 20 (+10)");
    }

    #[test]
    fn a_shorter_body_costs_less_when_used() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(10), &prose(5));

        assert_eq!(change(&item, &text).text, "When used ≈ 10 → 5 (−5)");
    }

    #[test]
    fn both_changes_are_listed_every_session_first_joined_by_a_dot() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(20), &prose(5));

        assert_eq!(
            change(&item, &text).text,
            "Every session ≈ 10 → 20 (+10) · When used ≈ 10 → 5 (−5)"
        );
    }

    #[test]
    fn a_save_that_changes_no_cost_says_the_cost_stays_the_same() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(10), &prose(10));

        let change = change(&item, &text);

        assert_eq!(change.before, change.after);
        assert_eq!(change.text, "The cost stays the same");
    }

    #[test]
    fn large_counts_are_shortened_in_both_numbers_and_the_difference() {
        let item = Item {
            body: prose(10_000),
            ..Item::new(
                Source::User,
                ItemType::ClaudeMd,
                "k",
                "CLAUDE.md".into(),
                "CLAUDE.md".into(),
            )
        };

        let change = change(&item, &prose(20_000));

        assert_eq!(change.text, "Every session ≈ 10k → 20k (+10k)");
    }

    #[test]
    fn a_nested_claude_md_changes_only_the_cost_when_used() {
        let project = PathBuf::from("/w/projects/app");
        let context = CostContext {
            project_root: Some(project.clone()),
        };
        let item = Item {
            body: prose(10),
            path: Some(project.join("packages/ui/CLAUDE.md")),
            ..Item::new(
                Source::Project,
                ItemType::ClaudeMd,
                "k",
                "CLAUDE.md".into(),
                "CLAUDE.md".into(),
            )
        };
        let listed = EnvItem::new(&item, item_cost(&item, &context), ItemState::Active, None);

        let change = cost_change(&item, &listed, &prose(20), &context);

        assert_eq!(change.text, "When used ≈ 10 → 20 (+10)");
    }

    #[test]
    fn the_change_counts_towards_the_totals_only_while_the_item_is_active() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(10), &prose(10));

        for (state, counted) in [
            (ItemState::Active, true),
            (ItemState::Shadowed, false),
            (ItemState::NeedsApproval, false),
            (ItemState::InactiveStyle, false),
        ] {
            let change = cost_change(&item, &listed(&item, state), &text, &CostContext::default());
            assert_eq!(change.counted, counted, "{state:?}");
        }
    }

    #[test]
    fn removing_several_items_sums_what_loads_and_counts_when_any_is_active() {
        let small = agent(&listing(10), &prose(10));
        let large = agent(&listing(20), &prose(5));
        let context = CostContext::default();
        let (small_active, large_active) = (
            listed(&small, ItemState::Active),
            listed(&large, ItemState::Active),
        );
        let large_shadowed = listed(&large, ItemState::Shadowed);

        let both = removal_cost_of_all(
            &[(&small, &small_active), (&large, &large_active)],
            &context,
        );
        let one_loads = removal_cost_of_all(
            &[(&small, &small_active), (&large, &large_shadowed)],
            &context,
        );

        assert_eq!(
            both.before,
            Cost {
                every_session: 30,
                when_used: 15
            }
        );
        assert_eq!(both.after, Cost::default());
        assert!(both.counted);
        assert_eq!(
            one_loads.before,
            Cost {
                every_session: 10,
                when_used: 10
            }
        );
        assert!(one_loads.counted);
    }

    #[test]
    fn removing_items_that_all_stay_off_sums_every_one_and_is_not_counted() {
        let small = agent(&listing(10), &prose(10));
        let large = agent(&listing(20), &prose(5));
        let shadowed = listed(&small, ItemState::Shadowed);
        let waiting = listed(&large, ItemState::NeedsApproval);

        let change = removal_cost_of_all(
            &[(&small, &shadowed), (&large, &waiting)],
            &CostContext::default(),
        );

        assert_eq!(
            change.before,
            Cost {
                every_session: 30,
                when_used: 15
            }
        );
        assert_eq!(change.after, Cost::default());
        assert!(!change.counted);
    }

    #[test]
    fn a_cost_change_serializes_with_the_names_the_page_reads() {
        let item = agent(&listing(10), &prose(10));
        let text = agent_file(&listing(20), &prose(10));

        assert_eq!(
            serde_json::to_value(change(&item, &text)).unwrap(),
            serde_json::json!({
                "before": { "everySession": 10, "whenUsed": 10 },
                "after": { "everySession": 20, "whenUsed": 10 },
                "counted": true,
                "text": "Every session ≈ 10 → 20 (+10)",
            })
        );
    }
}
