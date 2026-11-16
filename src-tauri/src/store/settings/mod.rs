//! The app's settings: the appearance and the owner's shortcut keys, kept in memory by `SettingsStore`.

pub mod commands;

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult};
use crate::lock::MutexExt;

/// Automatic follows macOS; Light and Dark are fixed (ADR 0026).
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

pub type Shortcuts = BTreeMap<String, Option<String>>;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub appearance: Appearance,
    /// The owner's key for a command id, overriding its default; `null` leaves the command without one.
    pub shortcuts: Shortcuts,
}

/// The settings every window reads; each edit returns whether anything changed, so unchanged edits announce
/// nothing.
#[derive(Default)]
pub struct SettingsStore {
    settings: Mutex<Settings>,
}

impl SettingsStore {
    pub fn get(&self) -> Settings {
        self.settings.lock_unpoisoned().clone()
    }

    fn update(&self, edit: impl FnOnce(&mut Settings)) -> bool {
        let mut settings = self.settings.lock_unpoisoned();
        let before = settings.clone();
        edit(&mut settings);
        *settings != before
    }

    pub fn set_appearance(&self, appearance: Appearance) -> bool {
        self.update(|s| s.appearance = appearance)
    }

    pub fn set_shortcut(&self, command: &str, key: Option<String>) -> AppResult<bool> {
        let command = command_id(command)?;
        let key = key.map(|key| required_key(&key)).transpose()?;
        Ok(self.update(|s| {
            s.shortcuts.insert(command, key);
        }))
    }

    /// Gives `command` the key and leaves `from`, which had it, without one, in one step.
    pub fn reassign_shortcut(&self, command: &str, key: &str, from: &str) -> AppResult<bool> {
        let command = command_id(command)?;
        let from = command_id(from)?;
        let key = required_key(key)?;
        Ok(self.update(|s| {
            if from != command {
                s.shortcuts.insert(from, None);
            }
            s.shortcuts.insert(command, Some(key));
        }))
    }

    /// Back to the command's default key; `from`, which has that key now, is left without one in the same step.
    pub fn reset_shortcut(&self, command: &str, from: Option<&str>) -> AppResult<bool> {
        let command = command_id(command)?;
        let from = from.map(command_id).transpose()?;
        Ok(self.update(|s| {
            if let Some(from) = from.filter(|from| *from != command) {
                s.shortcuts.insert(from, None);
            }
            s.shortcuts.remove(&command);
        }))
    }
}

fn command_id(raw: &str) -> AppResult<String> {
    let id = raw.trim();
    if id.is_empty() {
        return Err(AppError::Invalid("A shortcut needs a command".into()));
    }
    Ok(id.to_string())
}

fn required_key(raw: &str) -> AppResult<String> {
    let key = raw.trim();
    if key.is_empty() {
        return Err(AppError::InvalidField {
            field: "shortcut".into(),
            message: "A shortcut needs a key".into(),
        });
    }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(store: &SettingsStore, command: &str) -> Option<Option<String>> {
        store.get().shortcuts.get(command).cloned()
    }

    fn key(text: &str) -> Option<Option<String>> {
        Some(Some(text.to_string()))
    }

    #[test]
    fn a_new_store_has_the_system_appearance_and_no_shortcuts() {
        let settings = SettingsStore::default().get();
        assert_eq!(settings.appearance, Appearance::System);
        assert!(settings.shortcuts.is_empty());
    }

    #[test]
    fn setting_the_appearance_reports_whether_it_changed() {
        let store = SettingsStore::default();
        assert!(store.set_appearance(Appearance::Dark));
        assert!(!store.set_appearance(Appearance::Dark));
        assert_eq!(store.get().appearance, Appearance::Dark);
        assert!(store.set_appearance(Appearance::System));
    }

    #[test]
    fn settings_serialize_with_camel_case_fields_and_lowercase_appearance() {
        let store = SettingsStore::default();
        store.set_appearance(Appearance::Light);
        store
            .set_shortcut("app:quit", Some("Mod+Q".into()))
            .unwrap();
        store.set_shortcut("app:logs", None).unwrap();

        assert_eq!(
            serde_json::to_value(store.get()).unwrap(),
            serde_json::json!({
                "appearance": "light",
                "shortcuts": { "app:logs": null, "app:quit": "Mod+Q" },
            })
        );
    }

    #[test]
    fn setting_a_shortcut_stores_it_trimmed_and_reports_the_change() {
        let store = SettingsStore::default();

        assert_eq!(
            store.set_shortcut(" app:quit ", Some(" Mod+Q ".into())),
            Ok(true)
        );
        assert_eq!(shortcut(&store, "app:quit"), key("Mod+Q"));

        assert_eq!(
            store.set_shortcut("app:quit", Some("Mod+Q".into())),
            Ok(false)
        );
        assert_eq!(
            store.set_shortcut("app:quit", Some("Mod+Alt+Q".into())),
            Ok(true)
        );
    }

    #[test]
    fn setting_no_key_stores_an_explicit_none() {
        let store = SettingsStore::default();

        assert_eq!(store.set_shortcut("app:quit", None), Ok(true));
        assert_eq!(shortcut(&store, "app:quit"), Some(None));
        assert_eq!(store.set_shortcut("app:quit", None), Ok(false));
    }

    #[test]
    fn a_blank_command_is_invalid_in_every_edit() {
        let store = SettingsStore::default();
        for command in ["", "   "] {
            let errors = [
                store.set_shortcut(command, Some("Mod+K".into())),
                store.set_shortcut(command, None),
                store.reassign_shortcut(command, "Mod+K", "app:quit"),
                store.reassign_shortcut("app:quit", "Mod+K", command),
                store.reset_shortcut(command, None),
                store.reset_shortcut("app:quit", Some(command)),
            ];
            for result in errors {
                let err = result.unwrap_err();
                assert!(matches!(err, AppError::Invalid(_)), "{command:?}: {err:?}");
            }
        }
        assert!(store.get().shortcuts.is_empty());
    }

    #[test]
    fn a_blank_key_is_a_shortcut_field_error() {
        let store = SettingsStore::default();
        for blank in ["", "  "] {
            for result in [
                store.set_shortcut("app:quit", Some(blank.into())),
                store.reassign_shortcut("app:quit", blank, "app:logs"),
            ] {
                let err = result.unwrap_err();
                assert_eq!(err.field().map(|f| f.path), Some("shortcut"), "{blank:?}");
            }
        }
        assert!(store.get().shortcuts.is_empty());
    }

    #[test]
    fn reassigning_gives_the_key_and_clears_the_previous_owner() {
        let store = SettingsStore::default();
        store
            .set_shortcut("app:logs", Some("Mod+L".into()))
            .unwrap();

        assert_eq!(
            store.reassign_shortcut("app:quit", " Mod+L ", "app:logs"),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "app:quit"), key("Mod+L"));
        assert_eq!(shortcut(&store, "app:logs"), Some(None));
        assert_eq!(
            store.reassign_shortcut("app:quit", "Mod+L", "app:logs"),
            Ok(false)
        );
    }

    #[test]
    fn reassigning_to_the_same_command_keeps_its_key() {
        let store = SettingsStore::default();

        assert_eq!(
            store.reassign_shortcut("app:quit", "Mod+L", "app:quit"),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "app:quit"), key("Mod+L"));
        assert_eq!(
            store.reassign_shortcut("app:quit", "Mod+L", "app:quit"),
            Ok(false)
        );
    }

    #[test]
    fn resetting_removes_the_override_and_clears_the_previous_owner() {
        let store = SettingsStore::default();
        store
            .set_shortcut("app:quit", Some("Mod+Alt+Q".into()))
            .unwrap();
        store
            .set_shortcut("app:logs", Some("Mod+Q".into()))
            .unwrap();

        assert_eq!(store.reset_shortcut("app:quit", Some("app:logs")), Ok(true));

        assert_eq!(shortcut(&store, "app:quit"), None);
        assert_eq!(shortcut(&store, "app:logs"), Some(None));
        assert_eq!(
            store.reset_shortcut("app:quit", Some("app:logs")),
            Ok(false)
        );
    }

    #[test]
    fn resetting_without_a_previous_owner_only_removes_the_override() {
        let store = SettingsStore::default();
        store
            .set_shortcut("app:quit", Some("Mod+Alt+Q".into()))
            .unwrap();

        assert_eq!(store.reset_shortcut(" app:quit ", None), Ok(true));

        assert!(store.get().shortcuts.is_empty());
        assert_eq!(store.reset_shortcut("app:quit", None), Ok(false));
    }

    #[test]
    fn resetting_a_command_that_is_its_own_previous_owner_leaves_no_override() {
        let store = SettingsStore::default();
        store.set_shortcut("app:quit", None).unwrap();

        assert_eq!(store.reset_shortcut("app:quit", Some("app:quit")), Ok(true));

        assert_eq!(shortcut(&store, "app:quit"), None);
        assert!(store.get().shortcuts.is_empty());
    }
}
