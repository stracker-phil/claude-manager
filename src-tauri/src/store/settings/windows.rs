//! The settings that measure a session: the warning threshold and the context windows that show a bar, at least one.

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
    /// It shows a bar in the sidebar and the overview.
    pub shown: bool,
    /// The only window shown: it can't be hidden.
    pub locked: bool,
}

/// Every window of `CONTEXT_WINDOWS`, shown when `shown` names it.
pub(super) fn window_choices(shown: &[u32]) -> Vec<ContextWindowChoice> {
    let only_one = shown.len() == 1;
    CONTEXT_WINDOWS
        .iter()
        .map(|&size| {
            let is_shown = shown.contains(&size);
            ContextWindowChoice {
                window: size,
                label: compact(size),
                shown: is_shown,
                locked: is_shown && only_one,
            }
        })
        .collect()
}

/// The windows of `CONTEXT_WINDOWS` that `sizes` names, smallest first; every window when it names none.
pub(super) fn shown_or_all(sizes: &[u32]) -> Vec<u32> {
    let known: Vec<u32> = CONTEXT_WINDOWS
        .iter()
        .copied()
        .filter(|size| sizes.contains(size))
        .collect();
    if known.is_empty() {
        CONTEXT_WINDOWS.to_vec()
    } else {
        known
    }
}

pub(super) fn lenient_warn_above<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u32, D::Error> {
    lenient_or(deserializer, WARNING_TOKENS)
}

fn windows_error(message: String) -> AppError {
    AppError::InvalidField {
        field: "contextWindows".into(),
        message,
    }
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
        self.settings.update(|s| {
            let changed = s.warn_above != tokens;
            s.warn_above = tokens;
            changed
        })
    }

    /// Shows the window `size` or hides it; a window Claude Code doesn't offer, or hiding the only one shown, is a
    /// `contextWindows` field error.
    pub fn toggle_context_window(&self, size: u32) -> AppResult<()> {
        if !CONTEXT_WINDOWS.contains(&size) {
            let offered: Vec<String> = CONTEXT_WINDOWS.iter().map(|w| compact(*w)).collect();
            return Err(windows_error(format!(
                "Claude Code offers {} windows",
                offered.join(" and ")
            )));
        }
        self.settings.update(|s| {
            if s.shown_windows == [size] {
                return Err(windows_error("Keep at least one window".into()));
            }
            let toggled: Vec<u32> = if s.shown_windows.contains(&size) {
                s.shown_windows
                    .iter()
                    .copied()
                    .filter(|known| *known != size)
                    .collect()
            } else {
                s.shown_windows.iter().copied().chain([size]).collect()
            };
            s.shown_windows = shown_or_all(&toggled);
            Ok(())
        })?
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

    fn shown(store: &SettingsStore) -> Vec<u32> {
        store
            .get()
            .context_windows
            .iter()
            .filter(|choice| choice.shown)
            .map(|choice| choice.window)
            .collect()
    }

    #[test]
    fn a_new_store_warns_above_30000_and_shows_every_window() {
        let settings = SettingsStore::default().get();

        assert_eq!(settings.warn_above, 30_000);
        assert_eq!(
            settings.context_windows,
            vec![
                ContextWindowChoice {
                    window: 200_000,
                    label: "200k".into(),
                    shown: true,
                    locked: false
                },
                ContextWindowChoice {
                    window: 1_000_000,
                    label: "1M".into(),
                    shown: true,
                    locked: false
                },
            ]
        );
        assert_eq!(
            settings.budget(),
            Budget {
                core_tokens: 16_000,
                warn_above: 30_000,
                windows: vec![200_000, 1_000_000],
            }
        );
    }

    #[test]
    fn the_budget_keeps_only_the_shown_windows() {
        let store = SettingsStore::default();
        store.set_warn_above(45_000).unwrap();
        store.toggle_context_window(200_000).unwrap();

        assert_eq!(
            store.get().budget(),
            Budget {
                core_tokens: 16_000,
                warn_above: 45_000,
                windows: vec![1_000_000],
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
    fn unknown_windows_and_repeats_are_dropped_on_load() {
        for (text, expected) in [
            ("[1000000, 200000, 200000]", vec![200_000, 1_000_000]),
            ("[1000000, 5, 1000000]", vec![1_000_000]),
            ("[200000]", vec![200_000]),
        ] {
            let (_dir, store) = store_with(&format!(r#"{{"contextWindows":{text}}}"#));

            assert_eq!(shown(&store), expected, "{text}");
        }
    }

    #[test]
    fn no_known_window_loads_as_every_window() {
        for text in ["[]", "[5, 7]", "\"big\"", "null", "{}"] {
            let (_dir, store) = store_with(&format!(r#"{{"contextWindows":{text}}}"#));

            assert_eq!(shown(&store), vec![200_000, 1_000_000], "{text}");
        }
    }

    #[test]
    fn the_only_window_shown_is_locked() {
        let (_dir, store) = store_with(r#"{"contextWindows":[1000000]}"#);

        let choices = store.get().context_windows;

        assert_eq!(
            choices
                .iter()
                .map(|c| (c.window, c.shown, c.locked))
                .collect::<Vec<_>>(),
            vec![(200_000, false, false), (1_000_000, true, true)]
        );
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
    fn toggling_a_shown_window_hides_it() {
        let store = SettingsStore::default();

        store.toggle_context_window(1_000_000).unwrap();

        assert_eq!(shown(&store), vec![200_000]);
        assert_eq!(
            store
                .get()
                .context_windows
                .iter()
                .map(|c| (c.shown, c.locked))
                .collect::<Vec<_>>(),
            vec![(true, true), (false, false)]
        );
    }

    #[test]
    fn toggling_a_hidden_window_shows_it_and_keeps_the_windows_sorted() {
        let store = SettingsStore::default();
        store.toggle_context_window(200_000).unwrap();
        assert_eq!(shown(&store), vec![1_000_000]);

        store.toggle_context_window(200_000).unwrap();

        assert_eq!(shown(&store), vec![200_000, 1_000_000]);
        assert_eq!(
            store.get().budget().windows,
            vec![200_000, 1_000_000],
            "the budget reads them smallest first"
        );
    }

    #[test]
    fn the_only_window_shown_cannot_be_hidden() {
        let store = SettingsStore::default();
        store.toggle_context_window(200_000).unwrap();

        let err = store.toggle_context_window(1_000_000).unwrap_err();

        let field = err.field().unwrap();
        assert_eq!(field.path, "contextWindows");
        assert_eq!(field.message, "Keep at least one window");
        assert_eq!(shown(&store), vec![1_000_000]);
    }

    #[test]
    fn an_unknown_window_is_a_field_error_naming_the_offered_ones() {
        let store = SettingsStore::default();

        let err = store.toggle_context_window(500_000).unwrap_err();

        let field = err.field().unwrap();
        assert_eq!(field.path, "contextWindows");
        assert!(field.message.contains("200k"), "{}", field.message);
        assert!(field.message.contains("1M"), "{}", field.message);
        assert_eq!(shown(&store), vec![200_000, 1_000_000]);
    }

    #[test]
    fn the_threshold_and_windows_survive_a_reopen() {
        let dir = temp_config_dir();
        let store = SettingsStore::open(dir.path());
        store.set_warn_above(60_000).unwrap();
        store.toggle_context_window(200_000).unwrap();

        let reopened = SettingsStore::open(dir.path()).get();

        assert_eq!(reopened.warn_above, 60_000);
        assert_eq!(reopened, store.get());
        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(saved["warnAbove"], serde_json::json!(60_000));
        assert_eq!(saved["contextWindows"], serde_json::json!([1_000_000]));
    }
}
