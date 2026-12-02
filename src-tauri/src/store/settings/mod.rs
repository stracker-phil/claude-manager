//! The app's settings: the appearance, Claude Code's core share, the warning threshold, the context windows with
//! bars, the terminal app and the profile folders the owner added in `settings.json` and
//! the owner's shortcut keys in `keybindings.json`, both through `JsonStore` and read as one `Settings` by
//! every window.

pub mod commands;
mod keybindings;
mod windows;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use self::keybindings::Keybindings;
pub use self::windows::{ContextWindowChoice, MAX_WARN_ABOVE, MIN_WARN_ABOVE};
use self::windows::{known_window, window_choices};
use crate::cost::{Budget, CONTEXT_WINDOWS, WARNING_TOKENS};
use crate::error::{AppError, AppResult};
use crate::store::json_store::JsonStore;
use crate::store::lenient::{lenient, lenient_list};
use crate::terminal::TerminalApp;

const SETTINGS_FILE: &str = "settings.json";
const KEYBINDINGS_FILE: &str = "keybindings.json";

/// Default puts a dark chrome beside light content; Automatic follows macOS; Light and Dark are fixed
/// (ADR 0039).
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    Default,
    System,
    Light,
    Dark,
}

pub type Shortcuts = BTreeMap<String, Option<String>>;

/// Claude Code's system prompt and built-in tools, in tokens, when the owner hasn't set another estimate.
pub const DEFAULT_CORE_TOKENS: u32 = 16_000;
/// Above this the share would be no estimate of Claude Code's core but a mistake.
pub const MAX_CORE_TOKENS: u32 = 200_000;

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub appearance: Appearance,
    /// The owner's key for a command id, overriding its default; `null` leaves the command without one.
    pub shortcuts: Shortcuts,
    /// Claude Code's system prompt and built-in tools, in tokens (an estimate the owner can change).
    pub core_tokens: u32,
    /// The every-session total above which the status bar and the overview warn, in tokens.
    pub warn_above: u32,
    /// Every context window Claude Code offers, smallest first; the selected one is what a session gets when the
    /// session logs don't show it.
    pub context_windows: Vec<ContextWindowChoice>,
    /// The terminal app Launch Claude Code opens.
    pub terminal: TerminalApp,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            shortcuts: Shortcuts::default(),
            core_tokens: DEFAULT_CORE_TOKENS,
            warn_above: WARNING_TOKENS,
            context_windows: window_choices(CONTEXT_WINDOWS[0]),
            terminal: TerminalApp::default(),
        }
    }
}

impl Settings {
    /// What the totals are measured against.
    pub fn budget(&self) -> Budget {
        Budget {
            core_tokens: self.core_tokens,
            warn_above: self.warn_above,
            default_window: self
                .context_windows
                .iter()
                .find(|choice| choice.selected)
                .map_or(CONTEXT_WINDOWS[0], |choice| choice.window),
        }
    }
}

/// `settings.json`; a field of the wrong shape loads as its default (ADR 0013), a core share above the maximum
/// as the maximum.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
struct SettingsFile {
    #[serde(deserialize_with = "lenient")]
    appearance: Appearance,
    /// Claude Code's own share of every session; counted in the environment's every-session total.
    #[serde(deserialize_with = "lenient_core_tokens")]
    core_tokens: u32,
    #[serde(deserialize_with = "windows::lenient_warn_above")]
    warn_above: u32,
    /// The window a session gets when the session logs don't show it; an unknown one is the smallest.
    #[serde(deserialize_with = "windows::lenient_window")]
    context_window: u32,
    #[serde(deserialize_with = "lenient")]
    terminal: TerminalApp,
    /// Profile folders added in Settings → Profiles.
    #[serde(deserialize_with = "lenient_list")]
    extra_profile_dirs: Vec<PathBuf>,
}

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            core_tokens: DEFAULT_CORE_TOKENS,
            warn_above: WARNING_TOKENS,
            context_window: CONTEXT_WINDOWS[0],
            terminal: TerminalApp::default(),
            extra_profile_dirs: Vec::new(),
        }
    }
}

impl SettingsFile {
    /// Every value back within its range; profile folders that aren't absolute and repeats dropped.
    fn repaired(self) -> Self {
        let mut extra_profile_dirs: Vec<PathBuf> = Vec::new();
        for dir in self.extra_profile_dirs {
            if dir.is_absolute() && !extra_profile_dirs.contains(&dir) {
                extra_profile_dirs.push(dir);
            }
        }
        Self {
            core_tokens: self.core_tokens.min(MAX_CORE_TOKENS),
            warn_above: self.warn_above.clamp(MIN_WARN_ABOVE, MAX_WARN_ABOVE),
            context_window: known_window(self.context_window),
            extra_profile_dirs,
            ..self
        }
    }
}

/// Like `lenient`, but a core share of the wrong shape falls back to `DEFAULT_CORE_TOKENS`, not 0.
fn lenient_core_tokens<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(u32::deserialize(value).unwrap_or(DEFAULT_CORE_TOKENS))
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
            settings: JsonStore::open_with(dir.join(SETTINGS_FILE), SettingsFile::repaired),
            keybindings: JsonStore::open(dir.join(KEYBINDINGS_FILE)),
        }
    }

    pub fn get(&self) -> Settings {
        let file = self.settings.read(SettingsFile::clone);
        Settings {
            appearance: file.appearance,
            shortcuts: self.keybindings.read(|k| k.0.clone()),
            core_tokens: file.core_tokens,
            warn_above: file.warn_above,
            context_windows: window_choices(file.context_window),
            terminal: file.terminal,
        }
    }

    fn update_shortcuts(&self, edit: impl FnOnce(&mut Shortcuts)) -> AppResult<bool> {
        self.keybindings
            .update(|keybindings| {
                let before = keybindings.0.clone();
                edit(&mut keybindings.0);
                keybindings.0 != before
            })
            .map_err(AppError::from)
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

    /// Whether it changed; more than `MAX_CORE_TOKENS` is a `coreTokens` field error.
    pub fn set_core_tokens(&self, tokens: u32) -> AppResult<bool> {
        if tokens > MAX_CORE_TOKENS {
            return Err(AppError::InvalidField {
                field: "coreTokens".into(),
                message: format!("At most {MAX_CORE_TOKENS} tokens"),
            });
        }
        self.settings
            .update(|s| {
                let changed = s.core_tokens != tokens;
                s.core_tokens = tokens;
                changed
            })
            .map_err(AppError::from)
    }

    /// Whether it changed.
    pub fn set_terminal(&self, terminal: TerminalApp) -> AppResult<bool> {
        self.settings
            .update(|s| {
                let changed = s.terminal != terminal;
                s.terminal = terminal;
                changed
            })
            .map_err(AppError::from)
    }

    /// The profile folders added in Settings → Profiles, in the order they were added.
    pub fn extra_profile_dirs(&self) -> Vec<PathBuf> {
        self.settings.read(|s| s.extra_profile_dirs.clone())
    }

    /// Adds the profile folder `dir` (absolute) at the end; whether it was new.
    pub fn add_profile_dir(&self, dir: &Path) -> AppResult<bool> {
        if !dir.is_absolute() {
            return Err(AppError::Invalid(format!(
                "{} is not an absolute path",
                dir.display()
            )));
        }
        self.settings
            .update(|s| {
                let new = !s.extra_profile_dirs.iter().any(|known| known == dir);
                if new {
                    s.extra_profile_dirs.push(dir.to_path_buf());
                }
                new
            })
            .map_err(AppError::from)
    }

    /// Removes the added profile folder `dir`; whether it was there.
    pub fn remove_profile_dir(&self, dir: &Path) -> AppResult<bool> {
        self.settings
            .update(|s| {
                let before = s.extra_profile_dirs.len();
                s.extra_profile_dirs.retain(|known| known != dir);
                s.extra_profile_dirs.len() != before
            })
            .map_err(AppError::from)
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
    fn a_new_store_has_the_default_appearance_and_no_shortcuts() {
        let settings = SettingsStore::default().get();
        assert_eq!(settings.appearance, Appearance::Default);
        assert!(settings.shortcuts.is_empty());
    }

    #[test]
    fn every_appearance_serializes_lowercase() {
        for (appearance, expected) in [
            (Appearance::Default, "default"),
            (Appearance::System, "system"),
            (Appearance::Light, "light"),
            (Appearance::Dark, "dark"),
        ] {
            assert_eq!(
                serde_json::to_value(appearance).unwrap(),
                serde_json::json!(expected),
                "{expected}"
            );
        }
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
                "coreTokens": 16000,
                "warnAbove": 30000,
                "contextWindows": [
                    { "window": 200000, "label": "200k", "selected": true },
                    { "window": 1000000, "label": "1M", "selected": false },
                ],
                "terminal": "terminal",
            })
        );
    }

    #[test]
    fn setting_the_terminal_reports_whether_it_changed() {
        let store = SettingsStore::default();
        assert_eq!(store.get().terminal, TerminalApp::Terminal);

        assert_eq!(store.set_terminal(TerminalApp::Ghostty), Ok(true));
        assert_eq!(store.set_terminal(TerminalApp::Ghostty), Ok(false));
        assert_eq!(store.get().terminal, TerminalApp::Ghostty);
        assert_eq!(store.set_terminal(TerminalApp::Terminal), Ok(true));
    }

    #[test]
    fn adding_a_profile_folder_reports_whether_it_was_new_and_keeps_the_order() {
        let store = SettingsStore::default();
        assert!(store.extra_profile_dirs().is_empty());

        assert_eq!(store.add_profile_dir(Path::new("/w/profiles/a")), Ok(true));
        assert_eq!(store.add_profile_dir(Path::new("/w/profiles/b")), Ok(true));
        assert_eq!(store.add_profile_dir(Path::new("/w/profiles/a")), Ok(false));

        assert_eq!(
            store.extra_profile_dirs(),
            [
                PathBuf::from("/w/profiles/a"),
                PathBuf::from("/w/profiles/b")
            ]
        );
    }

    #[test]
    fn a_relative_profile_folder_is_refused() {
        let store = SettingsStore::default();

        let err = store.add_profile_dir(Path::new("profiles/a")).unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::Invalid);
        assert!(store.extra_profile_dirs().is_empty());
    }

    #[test]
    fn removing_a_profile_folder_reports_whether_it_was_there() {
        let store = SettingsStore::default();
        store.add_profile_dir(Path::new("/w/profiles/a")).unwrap();
        store.add_profile_dir(Path::new("/w/profiles/b")).unwrap();

        assert_eq!(
            store.remove_profile_dir(Path::new("/w/profiles/a")),
            Ok(true)
        );
        assert_eq!(
            store.remove_profile_dir(Path::new("/w/profiles/a")),
            Ok(false)
        );

        assert_eq!(store.extra_profile_dirs(), [PathBuf::from("/w/profiles/b")]);
    }

    #[test]
    fn a_new_store_estimates_claude_codes_core_at_the_default() {
        assert_eq!(SettingsStore::default().get().core_tokens, 16_000);
    }

    #[test]
    fn setting_the_core_tokens_reports_whether_it_changed() {
        let store = SettingsStore::default();

        assert_eq!(store.set_core_tokens(12_000), Ok(true));
        assert_eq!(store.set_core_tokens(12_000), Ok(false));
        assert_eq!(store.get().core_tokens, 12_000);
        assert_eq!(store.set_core_tokens(0), Ok(true));
        assert_eq!(store.get().core_tokens, 0);
    }

    #[test]
    fn the_core_tokens_accept_the_maximum_and_refuse_more() {
        let store = SettingsStore::default();

        assert_eq!(store.set_core_tokens(MAX_CORE_TOKENS), Ok(true));

        let err = store.set_core_tokens(MAX_CORE_TOKENS + 1).unwrap_err();
        assert_eq!(err.field().map(|f| f.path), Some("coreTokens"));
        assert_eq!(store.get().core_tokens, MAX_CORE_TOKENS);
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
            assert_eq!(
                settings,
                serde_json::json!({
                    "appearance": "light",
                    "coreTokens": 16000,
                    "warnAbove": 30000,
                    "contextWindow": 200000,
                    "terminal": "terminal",
                    "extraProfileDirs": []
                })
            );
            assert_eq!(keybindings, serde_json::json!({ "app:quit": "Mod+Q" }));
        }

        #[test]
        fn added_profile_folders_survive_a_reopen_in_the_order_they_were_added() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store.add_profile_dir(Path::new("/w/profiles/b")).unwrap();
            store.add_profile_dir(Path::new("/w/profiles/a")).unwrap();

            assert_eq!(
                SettingsStore::open(dir.path()).extra_profile_dirs(),
                [
                    PathBuf::from("/w/profiles/b"),
                    PathBuf::from("/w/profiles/a")
                ]
            );
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap())
                    .unwrap();
            assert_eq!(
                saved["extraProfileDirs"],
                serde_json::json!(["/w/profiles/b", "/w/profiles/a"])
            );
        }

        #[test]
        fn profile_folders_are_repaired_on_load() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"appearance":"dark","extraProfileDirs":["/w/p/a","relative/b",5,"/w/p/a",null,"/w/p/c"]}"#,
            )
            .unwrap();

            let store = SettingsStore::open(dir.path());

            assert_eq!(
                store.extra_profile_dirs(),
                [PathBuf::from("/w/p/a"), PathBuf::from("/w/p/c")]
            );
            assert_eq!(store.get().appearance, Appearance::Dark);
            assert!(corrupt_files(dir.path()).is_empty());
        }

        #[test]
        fn profile_folders_of_the_wrong_shape_load_as_none() {
            for text in ["\"/w/p\"", "5", "null", "{}"] {
                let dir = temp_config_dir();
                fs::write(
                    dir.path().join("settings.json"),
                    format!(r#"{{"appearance":"dark","extraProfileDirs":{text}}}"#),
                )
                .unwrap();

                let store = SettingsStore::open(dir.path());

                assert!(store.extra_profile_dirs().is_empty(), "{text}");
                assert_eq!(store.get().appearance, Appearance::Dark, "{text}");
                assert!(corrupt_files(dir.path()).is_empty(), "{text}");
            }
        }

        #[test]
        fn the_terminal_survives_a_reopen_as_its_lowercase_name() {
            let dir = temp_config_dir();
            SettingsStore::open(dir.path())
                .set_terminal(TerminalApp::Iterm)
                .unwrap();

            assert_eq!(
                SettingsStore::open(dir.path()).get().terminal,
                TerminalApp::Iterm
            );
            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap())
                    .unwrap();
            assert_eq!(saved["terminal"], "iterm");
        }

        #[test]
        fn an_unknown_or_misshapen_terminal_loads_as_terminal() {
            for text in ["\"kitty\"", "5", "null", "[\"warp\"]", "{}"] {
                let dir = temp_config_dir();
                fs::write(
                    dir.path().join("settings.json"),
                    format!(r#"{{"appearance":"dark","terminal":{text}}}"#),
                )
                .unwrap();

                let settings = SettingsStore::open(dir.path()).get();

                assert_eq!(settings.terminal, TerminalApp::Terminal, "{text}");
                assert_eq!(settings.appearance, Appearance::Dark, "{text}");
                assert!(corrupt_files(dir.path()).is_empty(), "{text}");
            }
        }

        #[test]
        fn a_settings_file_without_a_terminal_loads_terminal() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"appearance":"light"}"#,
            )
            .unwrap();

            assert_eq!(
                SettingsStore::open(dir.path()).get().terminal,
                TerminalApp::Terminal
            );
        }

        #[test]
        fn the_core_tokens_survive_a_reopen() {
            let dir = temp_config_dir();
            SettingsStore::open(dir.path())
                .set_core_tokens(9_500)
                .unwrap();

            assert_eq!(SettingsStore::open(dir.path()).get().core_tokens, 9_500);
        }

        #[test]
        fn core_tokens_of_the_wrong_shape_load_as_the_default() {
            for text in ["\"lots\"", "-5", "1.5", "null", "[1]"] {
                let dir = temp_config_dir();
                fs::write(
                    dir.path().join("settings.json"),
                    format!(r#"{{"appearance":"dark","coreTokens":{text}}}"#),
                )
                .unwrap();

                let settings = SettingsStore::open(dir.path()).get();

                assert_eq!(settings.core_tokens, 16_000, "{text}");
                assert_eq!(settings.appearance, Appearance::Dark, "{text}");
                assert!(corrupt_files(dir.path()).is_empty(), "{text}");
            }
        }

        #[test]
        fn core_tokens_above_the_maximum_load_as_the_maximum() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"coreTokens":5000000}"#,
            )
            .unwrap();

            assert_eq!(
                SettingsStore::open(dir.path()).get().core_tokens,
                MAX_CORE_TOKENS
            );
        }

        #[test]
        fn a_settings_file_without_core_tokens_loads_the_default() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"appearance":"light"}"#,
            )
            .unwrap();

            assert_eq!(SettingsStore::open(dir.path()).get().core_tokens, 16_000);
        }

        #[test]
        fn a_saved_system_appearance_still_loads_as_system() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"appearance":"system"}"#,
            )
            .unwrap();

            let settings = SettingsStore::open(dir.path()).get();

            assert_eq!(settings.appearance, Appearance::System);
            assert!(corrupt_files(dir.path()).is_empty());
        }

        #[test]
        fn an_unknown_appearance_loads_as_default_and_leaves_the_other_files_intact() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("settings.json"), r#"{"appearance":"neon"}"#).unwrap();
            fs::write(
                dir.path().join("keybindings.json"),
                r#"{"app:quit":"Mod+Q"}"#,
            )
            .unwrap();

            let settings = SettingsStore::open(dir.path()).get();

            assert_eq!(settings.appearance, Appearance::Default);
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
            assert_eq!(store.get().appearance, Appearance::Default);
        }
    }
}
