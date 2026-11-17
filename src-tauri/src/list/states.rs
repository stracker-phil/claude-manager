//! Why an item or import doesn't load, and the item a shadowed one loses to.

use super::rows::RowContext;
use crate::environment::{EnvItem, ItemState};
use crate::scan::{ImportState, MAX_IMPORT_HOPS};

/// How a shadowed item's note starts, before the winner.
pub const SHADOWED_BY: &str = "Shadowed by";

/// Why an item doesn't load, with `winner` named for a shadowed one.
pub fn state_reason(item: &EnvItem, winner: Option<&EnvItem>) -> Option<String> {
    match item.state {
        ItemState::Active => None,
        ItemState::Shadowed => Some(match winner {
            Some(winner) => format!("{SHADOWED_BY} {} ({})", winner.name, winner.source_label),
            None => "Shadowed".into(),
        }),
        ItemState::NeedsApproval => Some("Waiting for approval in Claude Code".into()),
        ItemState::InactiveStyle => Some("Not the chosen output style".into()),
        ItemState::Unavailable | ItemState::Disabled | ItemState::PluginDisabled => Some(
            item.state_reason
                .clone()
                .unwrap_or_else(|| "Not loaded".into()),
        ),
    }
}

/// Why an import doesn't load.
pub fn import_problem(state: ImportState) -> Option<String> {
    match state {
        ImportState::Loaded => None,
        ImportState::Missing => Some("Missing".into()),
        ImportState::Unreadable => Some("Can't read it".into()),
        ImportState::TooDeep => Some(format!(
            "Not loaded: Claude Code follows imports only {MAX_IMPORT_HOPS} deep"
        )),
    }
}

impl<'a> RowContext<'a> {
    /// Why the item doesn't load, with the winner named for a shadowed one.
    pub(super) fn reason(&self, item: &EnvItem) -> Option<String> {
        state_reason(item, self.winner(item))
    }

    /// The item that wins over a shadowed one.
    pub(super) fn winner(&self, item: &EnvItem) -> Option<&'a EnvItem> {
        item.shadowed_by.as_deref().and_then(|id| self.item(id))
    }
}
