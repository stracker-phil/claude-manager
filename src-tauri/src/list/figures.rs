//! The numbers a row shows: an item's every-session cost (none while it is off, `varies` for a hook that adds its
//! output), what it adds when used, and what counts towards the totals.

use crate::cost;
use crate::environment::{EnvItem, ItemState};
use crate::scan::{ItemType, hook_adds_context};

use super::labels::VARIES;

/// What an item adds while it loads: (every session, when used).
pub fn active_cost(item: &EnvItem) -> (u32, u32) {
    if item.state == ItemState::Active {
        (item.cost.every_session, item.cost.when_used)
    } else {
        (0, 0)
    }
}

/// What an item's row shows: none while it is off (Claude Code doesn't start it), `varies` for an active hook that
/// adds its output, else its every-session cost.
pub fn item_figure(item: &EnvItem) -> String {
    if adds_output(item) {
        return VARIES.into();
    }
    let (every_session, when_used) = shown_cost(item);
    figure(every_session, when_used)
}

/// The cost a row shows: what it costs when it loads, none while it is off.
pub fn shown_cost(item: &EnvItem) -> (u32, u32) {
    if item.state.is_off() {
        (0, 0)
    } else {
        (item.cost.every_session, item.cost.when_used)
    }
}

/// An active hook on a context event: what it prints is added to the context.
pub fn adds_output(item: &EnvItem) -> bool {
    item.item_type == ItemType::Hook
        && item.state == ItemState::Active
        && hook_adds_context(&item.slug)
}

/// The every-session cost; nothing for what never reaches the context.
pub fn figure(every_session: u32, when_used: u32) -> String {
    if every_session == 0 && when_used == 0 {
        String::new()
    } else {
        cost::compact(every_session)
    }
}

/// `+53 when used`, or `+53 in its own context` for an agent.
pub fn when_used(tokens: u32, words: &str) -> Option<String> {
    (tokens > 0).then(|| format!("+{} {words}", cost::compact(tokens)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::Cost;
    use crate::scan::{Item, Source};

    fn env_item(
        item_type: ItemType,
        slug: &str,
        every_session: u32,
        when_used: u32,
        state: ItemState,
    ) -> EnvItem {
        let item = Item::new(Source::User, item_type, slug, slug.into(), slug.into());
        EnvItem::new(
            &item,
            Cost {
                every_session,
                when_used,
            },
            state,
            None,
        )
    }

    const OFF_STATES: [ItemState; 3] = [
        ItemState::Unavailable,
        ItemState::Disabled,
        ItemState::PluginDisabled,
    ];

    #[test]
    fn an_active_item_shows_its_every_session_cost_and_what_it_adds_when_used() {
        let skill = env_item(ItemType::Skill, "release-notes", 30, 900, ItemState::Active);

        assert_eq!(item_figure(&skill), "30");
        assert_eq!(shown_cost(&skill), (30, 900));
        assert_eq!(active_cost(&skill), (30, 900));
    }

    #[test]
    fn an_item_that_is_off_shows_nothing_and_adds_nothing() {
        for state in OFF_STATES {
            let skill = env_item(ItemType::Skill, "release-notes", 30, 900, state);

            assert_eq!(item_figure(&skill), "", "{state:?}");
            assert_eq!(shown_cost(&skill), (0, 0), "{state:?}");
            assert_eq!(active_cost(&skill), (0, 0), "{state:?}");
        }
    }

    #[test]
    fn a_shadowed_item_still_shows_what_it_would_cost_but_adds_nothing() {
        let shadowed = env_item(
            ItemType::Skill,
            "release-notes",
            30,
            900,
            ItemState::Shadowed,
        );

        assert_eq!(item_figure(&shadowed), "30");
        assert_eq!(shown_cost(&shadowed), (30, 900));
        assert_eq!(active_cost(&shadowed), (0, 0));
    }

    #[test]
    fn an_active_hook_on_a_context_event_shows_varies() {
        for event in CONTEXT_EVENTS {
            let hook = env_item(ItemType::Hook, event, 0, 0, ItemState::Active);

            assert!(adds_output(&hook), "{event}");
            assert_eq!(item_figure(&hook), "varies", "{event}");
        }
    }

    const CONTEXT_EVENTS: [&str; 4] = [
        "SessionStart",
        "UserPromptSubmit",
        "PostToolUse",
        "SubagentStart",
    ];

    #[test]
    fn a_hook_on_another_event_or_one_that_is_off_shows_nothing() {
        let stop = env_item(ItemType::Hook, "Stop", 0, 0, ItemState::Active);
        assert!(!adds_output(&stop));
        assert_eq!(item_figure(&stop), "");

        for state in [ItemState::PluginDisabled, ItemState::Shadowed] {
            let hook = env_item(ItemType::Hook, "PostToolUse", 0, 0, state);

            assert!(!adds_output(&hook), "{state:?}");
            assert_eq!(item_figure(&hook), "", "{state:?}");
        }
    }

    #[test]
    fn only_hooks_add_their_output() {
        let skill = env_item(ItemType::Skill, "PostToolUse", 0, 0, ItemState::Active);

        assert!(!adds_output(&skill));
    }

    #[test]
    fn a_figure_is_empty_without_any_cost() {
        assert_eq!(figure(0, 0), "");
        assert_eq!(figure(1_200, 0), "1.2k");
    }

    #[test]
    fn when_used_words_follow_the_tokens_and_vanish_at_zero() {
        assert_eq!(when_used(0, "when used"), None);
        assert_eq!(
            when_used(600, "in its own context").as_deref(),
            Some("+600 in its own context")
        );
    }
}
