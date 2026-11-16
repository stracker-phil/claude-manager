//! The app's settings: the appearance in `settings.json` and the owner's shortcut keys in `keybindings.json`,
//! both through `JsonStore` and read as one `Settings` by every window.

pub mod commands;
mod keybindings;

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use self::keybindings::Keybindings;
use crate::error::{AppError, AppResult};
use crate::store::json_store::JsonStore;
use crate::store::lenient::lenient;

const SETTINGS_FILE: &str = "settings.json";
const KEYBINDINGS_FILE: &str = "keybindings.json";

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

/// `settings.json`; a field of the wrong shape loads as its default (ADR 0013).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
struct SettingsFile {
    #[serde(deserialize_with = "lenient")]
    appearance: Appearance,
}

/// The settings every window reads; each edit is saved before it takes effect and returns whether anything
/// changed, so unchanged edits announce nothing.
pub struct SettingsStore {
    settings: JsonStore<SettingsFile>,
    keybindings: JsonStore<Keybindings>,
}

#[cfg(test)]
impl Default for SettingsStore {
    fn default() -> Self {
        Self {
            settings: JsonStore::in_memory(SettingsFile::default()),
            keybindings: JsonStore::in_memory(Keybindings::default()),
        }
    }
}

impl SettingsStore {
    /// The settings saved in `dir`; missing files load the defaults.
    pub fn open(dir: &Path) -> Self {
        Self {
            settings: JsonStore::open(dir.join(SETTINGS_FILE)),
            keybindings: JsonStore::open(dir.join(KEYBINDINGS_FILE)),
        }
    }

    pub fn get(&self) -> Settings {
        Settings {
            appearance: self.settings.read(|s| s.appearance),
            shortcuts: self.keybindings.read(|k| k.0.clone()),
        }
    }

    fn update_shortcuts(&self, edit: impl FnOnce(&mut Shortcuts)) -> AppResult<bool> {
        self.keybindings.update(|keybindings| {
            let before = keybindings.0.clone();
            edit(&mut keybindings.0);
            keybindings.0 != before
        })
    }

    /// A failed save is logged and leaves the appearance as it was.
    pub fn set_appearance(&self, appearance: Appearance) -> bool {
        let changed = self.settings.update(|s| {
            let changed = s.appearance != appearance;
            s.appearance = appearance;
            changed
        });
        changed.unwrap_or_else(|e| {
            log::error!("Couldn't save the appearance: {e}");
            false
        })
    }

    pub fn set_shortcut(&self, command: &str, key: Option<String>) -> AppResult<bool> {
        let command = command_id(command)?;
        let key = key.map(|key| required_key(&key)).transpose()?;
        self.update_shortcuts(|s| {
            s.insert(command, key);
        })
    }

    /// Gives `command` the key and leaves `from`, which had it, without one, in one step.
    pub fn reassign_shortcut(&self, command: &str, key: &str, from: &str) -> AppResult<bool> {
        let command = command_id(command)?;
        let from = command_id(from)?;
        let key = required_key(key)?;
        self.update_shortcuts(|s| {
            if from != command {
                s.insert(from, None);
            }
            s.insert(command, Some(key));
        })
    }

    /// Back to the command's default key; `from`, which has that key now, is left without one in the same step.
    pub fn reset_shortcut(&self, command: &str, from: Option<&str>) -> AppResult<bool> {
        let command = command_id(command)?;
        let from = from.map(command_id).transpose()?;
        self.update_shortcuts(|s| {
            if let Some(from) = from.filter(|from| *from != command) {
                s.insert(from, None);
            }
            s.remove(&command);
        })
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

    mod on_disk {
        use super::*;
        use crate::test_support::temp_config_dir;
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        fn chmod(path: &Path, mode: u32) {
            fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
        }

        fn corrupt_files(dir: &Path) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| name.ends_with(".corrupt"))
                .collect();
            names.sort();
            names
        }

        #[test]
        fn appearance_and_shortcuts_survive_a_reopen() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            assert!(store.set_appearance(Appearance::Dark));
            store
                .set_shortcut("app:quit", Some("Mod+Q".into()))
                .unwrap();
            store.set_shortcut("app:logs", None).unwrap();

            let reopened = SettingsStore::open(dir.path()).get();

            assert_eq!(reopened, store.get());
            assert_eq!(reopened.appearance, Appearance::Dark);
            assert_eq!(reopened.shortcuts.len(), 2);
        }

        #[test]
        fn appearance_and_shortcuts_are_saved_in_separate_files() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store.set_appearance(Appearance::Light);
            store
                .set_shortcut("app:quit", Some("Mod+Q".into()))
                .unwrap();

            let settings: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap())
                    .unwrap();
            let keybindings: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("keybindings.json")).unwrap())
                    .unwrap();
            assert_eq!(settings, serde_json::json!({ "appearance": "light" }));
            assert_eq!(keybindings, serde_json::json!({ "app:quit": "Mod+Q" }));
        }

        #[test]
        fn an_unknown_appearance_loads_as_system_and_leaves_the_other_files_intact() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("settings.json"), r#"{"appearance":"neon"}"#).unwrap();
            fs::write(
                dir.path().join("keybindings.json"),
                r#"{"app:quit":"Mod+Q"}"#,
            )
            .unwrap();

            let settings = SettingsStore::open(dir.path()).get();

            assert_eq!(settings.appearance, Appearance::System);
            assert_eq!(
                settings.shortcuts.get("app:quit"),
                Some(&Some("Mod+Q".to_string()))
            );
            assert!(corrupt_files(dir.path()).is_empty());
        }

        #[test]
        fn a_corrupt_keybindings_file_is_moved_aside_and_settings_stay() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("settings.json"), r#"{"appearance":"dark"}"#).unwrap();
            fs::write(dir.path().join("keybindings.json"), "{ nope").unwrap();

            let settings = SettingsStore::open(dir.path()).get();

            assert_eq!(settings.appearance, Appearance::Dark);
            assert!(settings.shortcuts.is_empty());
            assert!(!dir.path().join("keybindings.json").exists());
            let corrupt = corrupt_files(dir.path());
            assert_eq!(corrupt.len(), 1);
            assert!(corrupt[0].starts_with("keybindings.json."), "{corrupt:?}");
        }

        #[test]
        fn keybindings_entries_are_repaired_on_load() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("keybindings.json"),
                r#"{"app:count":5,"  app:logs ":"  Mod+L ","":"Mod+X","app:blank":"   ","app:none":null,"app:list":["a"]}"#,
            )
            .unwrap();

            let shortcuts = SettingsStore::open(dir.path()).get().shortcuts;

            assert_eq!(
                serde_json::to_value(shortcuts).unwrap(),
                serde_json::json!({ "app:logs": "Mod+L", "app:none": null })
            );
        }

        #[test]
        fn a_keybindings_file_that_is_no_object_loads_empty() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("keybindings.json"), r#"["Mod+Q"]"#).unwrap();

            assert!(SettingsStore::open(dir.path()).get().shortcuts.is_empty());
        }

        #[test]
        fn a_failed_shortcut_save_returns_an_error_and_keeps_the_old_value() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store
                .set_shortcut("app:quit", Some("Mod+Q".into()))
                .unwrap();
            chmod(dir.path(), 0o500);

            let result = store.set_shortcut("app:quit", Some("Mod+W".into()));

            chmod(dir.path(), 0o700);
            assert_eq!(result.unwrap_err().kind(), crate::error::ErrorKind::Io);
            assert_eq!(shortcut(&store, "app:quit"), key("Mod+Q"));
        }

        #[test]
        fn set_appearance_reports_false_when_the_save_fails() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            chmod(dir.path(), 0o500);

            let changed = store.set_appearance(Appearance::Dark);

            chmod(dir.path(), 0o700);
            assert!(!changed);
            assert_eq!(store.get().appearance, Appearance::System);
        }
    }
}
