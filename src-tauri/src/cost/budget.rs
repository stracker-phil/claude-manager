//! What the owner's settings decide about the totals when the session logs don't: Claude Code's core share and the
//! context window, and always the every-session total above which the app warns.

use super::totals::{CONTEXT_WINDOWS, WARNING_TOKENS};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    /// Claude Code's system prompt and built-in tools, in tokens.
    pub core_tokens: u32,
    /// The every-session total above which a session is flagged.
    pub warn_above: u32,
    /// The window a session gets when the session logs don't show it; one of `CONTEXT_WINDOWS`.
    pub default_window: u32,
}

/// A budget with this core share, the default threshold and the smallest window.
impl From<u32> for Budget {
    fn from(core_tokens: u32) -> Self {
        Self {
            core_tokens,
            warn_above: WARNING_TOKENS,
            default_window: CONTEXT_WINDOWS[0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_from_a_core_share_warns_at_the_default_and_uses_the_smallest_window() {
        assert_eq!(
            Budget::from(12_000),
            Budget {
                core_tokens: 12_000,
                warn_above: 30_000,
                default_window: 200_000,
            }
        );
    }
}
