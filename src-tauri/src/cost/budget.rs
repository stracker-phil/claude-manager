//! What the owner's settings decide about the totals: Claude Code's core share, the every-session total above
//! which the app warns, and the context windows that show bars.

use super::totals::{CONTEXT_WINDOWS, WARNING_TOKENS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    /// Claude Code's system prompt and built-in tools, in tokens.
    pub core_tokens: u32,
    /// The every-session total above which a session is flagged.
    pub warn_above: u32,
    /// The context windows that show a bar, smallest first; some of `CONTEXT_WINDOWS`.
    pub windows: Vec<u32>,
}

/// A budget with this core share, the default threshold and every window.
impl From<u32> for Budget {
    fn from(core_tokens: u32) -> Self {
        Self {
            core_tokens,
            warn_above: WARNING_TOKENS,
            windows: CONTEXT_WINDOWS.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_from_a_core_share_warns_at_the_default_and_shows_every_window() {
        assert_eq!(
            Budget::from(12_000),
            Budget {
                core_tokens: 12_000,
                warn_above: 30_000,
                windows: vec![200_000, 1_000_000],
            }
        );
    }
}
