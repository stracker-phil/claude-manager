//! The settings that measure a session: the warning threshold and the context window a session gets when the
//! session logs don't show it.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use super::SettingsStore;
use crate::cost::{CONTEXT_WINDOWS, WARNING_TOKENS, compact};
use crate::error::{AppError, AppResult};
use crate::store::lenient::lenient_or;

/// The warning threshold's range: below it every session warns, above it none fits a window.
pub const MIN_WARN_ABOVE: u32 = 1_000;
pub const MAX_WARN_ABOVE: u32 = 1_000_000;

/// A context window Settings → Claude Code offers.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ContextWindowChoice {
    pub window: u32,
    /// `200k`, `1M`.
    pub label: String,
    /// The window a session gets when the session logs don't show it.
    pub selected: bool,
}

/// Every window of `CONTEXT_WINDOWS`, `selected` marked.
pub(super) fn window_choices(selected: u32) -> Vec<ContextWindowChoice> {
    CONTEXT_WINDOWS
        .iter()
        .map(|&size| ContextWindowChoice {
            window: size,
            label: compact(size),
            selected: size == selected,
        })
        .collect()
}

/// `size` when Claude Code offers it, else the smallest window.
pub(super) fn known_window(size: u32) -> u32 {
    if CONTEXT_WINDOWS.contains(&size) {
        size
    } else {
        CONTEXT_WINDOWS[0]
    }
}

pub(super) fn lenient_warn_above<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u32, D::Error> {
    lenient_or(deserializer, WARNING_TOKENS)
}

pub(super) fn lenient_window<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    lenient_or(deserializer, CONTEXT_WINDOWS[0])
}

impl SettingsStore {
    /// Whether it changed; outside `MIN_WARN_ABOVE`..=`MAX_WARN_ABOVE` is a `warnAbove` field error.
    pub fn set_warn_above(&self, tokens: u32) -> AppResult<bool> {
        if !(MIN_WARN_ABOVE..=MAX_WARN_ABOVE).contains(&tokens) {
            return Err(AppError::InvalidField {
                field: "warnAbove".into(),
                message: format!("Between {MIN_WARN_ABOVE} and {MAX_WARN_ABOVE} tokens"),
            });
        }
        self.settings
            .update(|s| {
                let changed = s.warn_above != tokens;
                s.warn_above = tokens;
                changed
            })
            .map_err(AppError::from)
    }

    /// Whether it changed; a window Claude Code doesn't offer is a `contextWindow` field error.
    pub fn set_context_window(&self, size: u32) -> AppResult<bool> {
        if !CONTEXT_WINDOWS.contains(&size) {
            let offered: Vec<String> = CONTEXT_WINDOWS.iter().map(|w| compact(*w)).collect();
            return Err(AppError::InvalidField {
                field: "contextWindow".into(),
                message: format!("Claude Code offers {} windows", offered.join(" and ")),
            });
        }
        self.settings
            .update(|s| {
                let changed = s.context_window != size;
                s.context_window = size;
                changed
            })
            .map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::cost::Budget;
    use crate::test_support::temp_config_dir;

    fn store_with(settings_json: &str) -> (tempfile::TempDir, SettingsStore) {
        let dir = temp_config_dir();
        fs::write(dir.path().join("settings.json"), settings_json).unwrap();
        let store = SettingsStore::open(dir.path());
        (dir, store)
    }

    fn selected(store: &SettingsStore) -> Vec<u32> {
        store
            .get()
            .context_windows
            .iter()
            .filter(|choice| choice.selected)
            .map(|choice| choice.window)
            .collect()
    }

    #[test]
    fn a_new_store_warns_above_30000_and_selects_the_smallest_window() {
        let settings = SettingsStore::default().get();

        assert_eq!(settings.warn_above, 30_000);
        assert_eq!(
            settings.context_windows,
            vec![
                ContextWindowChoice {
                    window: 200_000,
                    label: "200k".into(),
                    selected: true
                },
                ContextWindowChoice {
                    window: 1_000_000,
                    label: "1M".into(),
                    selected: false
                },
            ]
        );
        assert_eq!(
            settings.budget(),
            Budget {
                core_tokens: 16_000,
                warn_above: 30_000,
                default_window: 200_000,
            }
        );
    }

    #[test]
    fn the_budget_carries_the_threshold_and_the_selected_window() {
        let store = SettingsStore::default();
        store.set_warn_above(45_000).unwrap();
        store.set_context_window(1_000_000).unwrap();

        assert_eq!(
            store.get().budget(),
            Budget {
                core_tokens: 16_000,
                warn_above: 45_000,
                default_window: 1_000_000,
            }
        );
    }

    #[test]
    fn a_misshapen_warn_above_loads_as_the_default() {
        for text in ["\"lots\"", "-5", "1.5", "null", "[1]"] {
            let (_dir, store) = store_with(&format!(r#"{{"warnAbove":{text}}}"#));

            assert_eq!(store.get().warn_above, 30_000, "{text}");
        }
    }

    #[test]
    fn a_warn_above_out_of_range_loads_clamped() {
        for (text, expected) in [
            ("0", MIN_WARN_ABOVE),
            ("999", MIN_WARN_ABOVE),
            ("1000", 1_000),
            ("1000000", 1_000_000),
            ("5000000", MAX_WARN_ABOVE),
        ] {
            let (_dir, store) = store_with(&format!(r#"{{"warnAbove":{text}}}"#));

            assert_eq!(store.get().warn_above, expected, "{text}");
        }
    }

    #[test]
    fn a_saved_context_window_loads_selected() {
        for (text, expected) in [("200000", 200_000), ("1000000", 1_000_000)] {
            let (_dir, store) = store_with(&format!(r#"{{"contextWindow":{text}}}"#));

            assert_eq!(selected(&store), vec![expected], "{text}");
            assert_eq!(store.get().budget().default_window, expected, "{text}");
        }
    }

    #[test]
    fn an_unknown_or_misshapen_context_window_loads_as_the_smallest() {
        for text in [
            "500000",
            "0",
            "-5",
            "1.5",
            "\"big\"",
            "null",
            "[1000000]",
            "{}",
        ] {
            let (_dir, store) = store_with(&format!(r#"{{"contextWindow":{text}}}"#));

            assert_eq!(selected(&store), vec![200_000], "{text}");
        }
    }

    #[test]
    fn a_settings_file_without_a_context_window_selects_the_smallest() {
        let (_dir, store) = store_with(r#"{"warnAbove":40000}"#);

        assert_eq!(selected(&store), vec![200_000]);
        assert_eq!(store.get().warn_above, 40_000);
    }

    #[test]
    fn setting_warn_above_reports_whether_it_changed() {
        let store = SettingsStore::default();

        assert_eq!(store.set_warn_above(50_000), Ok(true));
        assert_eq!(store.set_warn_above(50_000), Ok(false));
        assert_eq!(store.get().warn_above, 50_000);
    }

    #[test]
    fn warn_above_accepts_both_ends_of_its_range() {
        let store = SettingsStore::default();

        assert_eq!(store.set_warn_above(MIN_WARN_ABOVE), Ok(true));
        assert_eq!(store.set_warn_above(MAX_WARN_ABOVE), Ok(true));
        assert_eq!(store.get().warn_above, MAX_WARN_ABOVE);
    }

    #[test]
    fn warn_above_outside_its_range_is_a_field_error_and_changes_nothing() {
        let store = SettingsStore::default();
        for tokens in [0, MIN_WARN_ABOVE - 1, MAX_WARN_ABOVE + 1, u32::MAX] {
            let err = store.set_warn_above(tokens).unwrap_err();

            assert_eq!(err.field().map(|f| f.path), Some("warnAbove"), "{tokens}");
        }
        assert_eq!(store.get().warn_above, 30_000);
    }

    #[test]
    fn setting_the_context_window_reports_whether_it_changed_and_moves_the_selection() {
        let store = SettingsStore::default();

        assert_eq!(store.set_context_window(200_000), Ok(false));
        assert_eq!(store.set_context_window(1_000_000), Ok(true));
        assert_eq!(store.set_context_window(1_000_000), Ok(false));
        assert_eq!(selected(&store), vec![1_000_000]);
        assert_eq!(store.set_context_window(200_000), Ok(true));
        assert_eq!(selected(&store), vec![200_000]);
    }

    #[test]
    fn an_unknown_context_window_is_a_field_error_naming_the_offered_ones_and_changes_nothing() {
        let store = SettingsStore::default();
        store.set_context_window(1_000_000).unwrap();

        for size in [0, 500_000, u32::MAX] {
            let err = store.set_context_window(size).unwrap_err();

            let field = err.field().unwrap();
            assert_eq!(field.path, "contextWindow", "{size}");
            assert_eq!(
                field.message, "Claude Code offers 200k and 1M windows",
                "{size}"
            );
        }
        assert_eq!(selected(&store), vec![1_000_000]);
    }

    #[test]
    fn the_threshold_and_window_survive_a_reopen() {
        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());
        store.set_warn_above(60_000).unwrap();
        store.set_context_window(1_000_000).unwrap();

        let reopened = SettingsStore::open(dir.path()).get();

        assert_eq!(reopened.warn_above, 60_000);
        assert_eq!(reopened, store.get());
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(saved["warnAbove"], serde_json::json!(60_000));
        assert_eq!(saved["contextWindow"], serde_json::json!(1_000_000));
    }
}
