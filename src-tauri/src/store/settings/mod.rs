//! The app's settings: the appearance, Claude Code's core share, the warning threshold, the context windows with
//! bars, the terminal app and the profile folders the owner added in `settings.json` and
//! the owner's shortcut keys in `keybindings.json`, both through `JsonStore` and read as one `Settings` by
//! every window.

pub mod commands;
mod keybindings;
mod windows;

use std::path::{Path, PathBuf};

use burrow_core::json_file::Loaded;
use burrow_core::keybindings::KeyEdit;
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

/// Default puts a dark chrome beside light content; Automatic follows macOS; Light and Dark are fixed
/// (ADR 0040).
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

pub use burrow_core::keys::KeyOverrides as Shortcuts;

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
    /// Whether the usage log records (Settings → Privacy & Data).
    pub record_usage: bool,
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
            record_usage: true,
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
    #[serde(deserialize_with = "lenient_on")]
    record_usage: bool,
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
            record_usage: true,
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

/// Like `lenient`, but a switch of the wrong shape is on, as it starts.
fn lenient_on<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(bool::deserialize(value).unwrap_or(true))
}

/// The settings every window reads; each edit is saved before it takes effect and returns whether anything
/// changed, so unchanged edits announce nothing.
pub struct SettingsStore {
    settings: JsonStore<SettingsFile>,
    keybindings: Keybindings,
    reset_at_launch: Vec<ResetFile>,
}

/// A file of the owner's that couldn't be read at launch, so the app started from its defaults; the broken file
/// is kept beside it as `kept_as`. Names only, never a path.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ResetFile {
    /// What started over: `Settings` or `Keyboard shortcuts`.
    pub label: String,
    pub file: String,
    pub kept_as: String,
}

#[cfg(test)]
impl Default for SettingsStore {
    fn default() -> Self {
        Self {
            settings: JsonStore::in_memory(SettingsFile::default()),
            keybindings: Keybindings::in_memory(),
            reset_at_launch: Vec::new(),
        }
    }
}

/// Where a broken file was moved, when that is how it loaded.
fn moved_aside_to(loaded: &Loaded) -> Option<PathBuf> {
    match loaded {
        Loaded::MovedAside { to } => Some(to.clone()),
        Loaded::Read | Loaded::Missing | Loaded::Broken | Loaded::Newer => None,
    }
}

fn reset_file(label: &str, file: &str, kept_path: Option<PathBuf>) -> Option<ResetFile> {
    let kept_as = kept_path?.file_name()?.to_string_lossy().into_owned();
    Some(ResetFile {
        label: label.to_string(),
        file: file.to_string(),
        kept_as,
    })
}

impl SettingsStore {
    /// The settings saved in `dir`; missing files load the defaults, broken ones are moved aside and reported.
    pub fn open(dir: &Path) -> Self {
        let settings = JsonStore::open_with(dir.join(SETTINGS_FILE), SettingsFile::repaired);
        let (keybindings, keys_moved_to) = Keybindings::open(dir);
        let reset_at_launch = [
            reset_file("Settings", SETTINGS_FILE, moved_aside_to(settings.loaded())),
            reset_file(
                "Keyboard shortcuts",
                keybindings::KEYBINDINGS_FILE,
                keys_moved_to,
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        Self {
            settings,
            keybindings,
            reset_at_launch,
        }
    }

    /// The owner's files that were broken at launch and replaced by defaults.
    pub fn reset_at_launch(&self) -> &[ResetFile] {
        &self.reset_at_launch
    }

    pub fn get(&self) -> Settings {
        let file = self.settings.read(SettingsFile::clone);
        Settings {
            appearance: file.appearance,
            shortcuts: self.keybindings.get(),
            core_tokens: file.core_tokens,
            warn_above: file.warn_above,
            context_windows: window_choices(file.context_window),
            terminal: file.terminal,
            record_usage: file.record_usage,
        }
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

    /// Whether it changed.
    pub fn set_record_usage(&self, on: bool) -> AppResult<bool> {
        self.settings
            .update(|s| {
                let changed = s.record_usage != on;
                s.record_usage = on;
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

    /// Saves one change of the owner's keys; whether it changed anything. A menu item's default key drops its override.
    pub fn edit_shortcut(&self, edit: &KeyEdit) -> AppResult<bool> {
        self.keybindings.apply(edit)
    }
}

#[cfg(test)]
impl SettingsStore {
    pub fn set_shortcut(&self, command: &str, key: Option<String>) -> AppResult<bool> {
        self.edit_shortcut(&match key {
            Some(key) => KeyEdit::set(command, key),
            None => KeyEdit::clear(command),
        })
    }

    pub fn reassign_shortcut(
        &self,
        command: &str,
        key: &str,
        from: Vec<String>,
    ) -> AppResult<bool> {
        self.edit_shortcut(&KeyEdit::set(command, key).taking_from(from))
    }

    pub fn reset_shortcut(&self, command: &str, from: Vec<String>) -> AppResult<bool> {
        self.edit_shortcut(&KeyEdit::reset(command).taking_from(from))
    }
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
            .set_shortcut("demo:quit", Some("Mod+Q".into()))
            .unwrap();
        store.set_shortcut("demo:logs", None).unwrap();

        assert_eq!(
            serde_json::to_value(store.get()).unwrap(),
            serde_json::json!({
                "appearance": "light",
                "shortcuts": { "demo:logs": null, "demo:quit": "Mod+Q" },
                "coreTokens": 16000,
                "warnAbove": 30000,
                "contextWindows": [
                    { "window": 200000, "label": "200k", "selected": true },
                    { "window": 1000000, "label": "1M", "selected": false },
                ],
                "terminal": "terminal",
                "recordUsage": true,
            })
        );
    }

    #[test]
    fn the_usage_log_records_by_default() {
        assert!(SettingsStore::default().get().record_usage);
    }

    #[test]
    fn setting_record_usage_reports_whether_it_changed() {
        let store = SettingsStore::default();

        assert_eq!(store.set_record_usage(true), Ok(false));
        assert_eq!(store.set_record_usage(false), Ok(true));
        assert_eq!(store.set_record_usage(false), Ok(false));
        assert!(!store.get().record_usage);
        assert_eq!(store.set_record_usage(true), Ok(true));
        assert!(store.get().record_usage);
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
            store.set_shortcut(" demo:quit ", Some(" Mod+Q ".into())),
            Ok(true)
        );
        assert_eq!(shortcut(&store, "demo:quit"), key("Mod+Q"));

        assert_eq!(
            store.set_shortcut("demo:quit", Some("Mod+Q".into())),
            Ok(false)
        );
        assert_eq!(
            store.set_shortcut("demo:quit", Some("Mod+Alt+Q".into())),
            Ok(true)
        );
    }

    #[test]
    fn setting_no_key_stores_an_explicit_none() {
        let store = SettingsStore::default();

        assert_eq!(store.set_shortcut("demo:quit", None), Ok(true));
        assert_eq!(shortcut(&store, "demo:quit"), Some(None));
        assert_eq!(store.set_shortcut("demo:quit", None), Ok(false));
    }

    #[test]
    fn a_blank_command_is_invalid_in_every_edit() {
        let store = SettingsStore::default();
        for command in ["", "   "] {
            let errors = [
                store.set_shortcut(command, Some("Mod+K".into())),
                store.set_shortcut(command, None),
                store.reassign_shortcut(command, "Mod+K", vec!["demo:quit".into()]),
                store.reassign_shortcut("demo:quit", "Mod+K", vec![command.into()]),
                store.reset_shortcut(command, vec![]),
                store.reset_shortcut("demo:quit", vec![command.into()]),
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
                store.set_shortcut("demo:quit", Some(blank.into())),
                store.reassign_shortcut("demo:quit", blank, vec!["demo:logs".into()]),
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
            .set_shortcut("demo:logs", Some("Mod+L".into()))
            .unwrap();

        assert_eq!(
            store.reassign_shortcut("demo:quit", " Mod+L ", vec!["demo:logs".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:quit"), key("Mod+L"));
        assert_eq!(shortcut(&store, "demo:logs"), Some(None));
        assert_eq!(
            store.reassign_shortcut("demo:quit", "Mod+L", vec!["demo:logs".into()]),
            Ok(false)
        );
    }

    #[test]
    fn reassigning_to_the_same_command_keeps_its_key() {
        let store = SettingsStore::default();

        assert_eq!(
            store.reassign_shortcut("demo:quit", "Mod+L", vec!["demo:quit".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:quit"), key("Mod+L"));
        assert_eq!(
            store.reassign_shortcut("demo:quit", "Mod+L", vec!["demo:quit".into()]),
            Ok(false)
        );
    }

    #[test]
    fn resetting_removes_the_override_and_clears_the_previous_owner() {
        let store = SettingsStore::default();
        store
            .set_shortcut("demo:quit", Some("Mod+Alt+Q".into()))
            .unwrap();
        store
            .set_shortcut("demo:logs", Some("Mod+Q".into()))
            .unwrap();

        assert_eq!(
            store.reset_shortcut("demo:quit", vec!["demo:logs".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:quit"), None);
        assert_eq!(shortcut(&store, "demo:logs"), Some(None));
        assert_eq!(
            store.reset_shortcut("demo:quit", vec!["demo:logs".into()]),
            Ok(false)
        );
    }

    #[test]
    fn resetting_without_a_previous_owner_only_removes_the_override() {
        let store = SettingsStore::default();
        store
            .set_shortcut("demo:quit", Some("Mod+Alt+Q".into()))
            .unwrap();

        assert_eq!(store.reset_shortcut(" demo:quit ", vec![]), Ok(true));

        assert!(store.get().shortcuts.is_empty());
        assert_eq!(store.reset_shortcut("demo:quit", vec![]), Ok(false));
    }

    #[test]
    fn resetting_a_command_that_is_its_own_previous_owner_leaves_no_override() {
        let store = SettingsStore::default();
        store.set_shortcut("demo:quit", None).unwrap();

        assert_eq!(
            store.reset_shortcut("demo:quit", vec!["demo:quit".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:quit"), None);
        assert!(store.get().shortcuts.is_empty());
    }

    #[test]
    fn a_menu_item_set_to_its_default_key_leaves_no_override() {
        let store = SettingsStore::default();
        store
            .set_shortcut("app:quit", Some("Mod+Alt+Q".into()))
            .unwrap();

        assert_eq!(
            store.set_shortcut("app:quit", Some("Mod+Q".into())),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "app:quit"), None);
        assert_eq!(
            store.set_shortcut("app:quit", Some("CmdOrCtrl+Q".into())),
            Ok(false)
        );
    }

    #[test]
    fn clearing_a_menu_item_without_a_default_key_leaves_no_override() {
        let store = SettingsStore::default();
        store
            .set_shortcut("app:logs", Some("Mod+Alt+L".into()))
            .unwrap();

        assert_eq!(store.set_shortcut("app:logs", None), Ok(true));

        assert_eq!(shortcut(&store, "app:logs"), None);
        assert_eq!(store.set_shortcut("app:logs", None), Ok(false));
    }

    #[test]
    fn clearing_a_menu_item_with_a_default_key_stores_an_explicit_none() {
        let store = SettingsStore::default();

        assert_eq!(store.set_shortcut("app:quit", None), Ok(true));

        assert_eq!(shortcut(&store, "app:quit"), Some(None));
    }

    #[test]
    fn keys_are_stored_in_their_normalised_form() {
        let store = SettingsStore::default();
        for (input, expected) in [
            ("CmdOrCtrl+Shift+K", "Mod+Shift+K"),
            ("shift+cmd+k", "Mod+Shift+K"),
            ("CmdOrCtrl+Comma", "Mod+,"),
        ] {
            store
                .set_shortcut("demo:search", Some(input.into()))
                .unwrap();
            assert_eq!(shortcut(&store, "demo:search"), key(expected), "{input}");
        }
        store
            .reassign_shortcut("demo:find", "CmdOrCtrl+Shift+F", vec![])
            .unwrap();
        assert_eq!(shortcut(&store, "demo:find"), key("Mod+Shift+F"));
    }

    #[test]
    fn text_without_exactly_one_key_is_a_shortcut_field_error() {
        let store = SettingsStore::default();
        for text in ["Mod+K+J", "Mod+Shift", "Shift+Alt"] {
            for result in [
                store.set_shortcut("demo:quit", Some(text.into())),
                store.reassign_shortcut("demo:quit", text, vec![]),
            ] {
                let err = result.unwrap_err();
                assert_eq!(err.field().map(|f| f.path), Some("shortcut"), "{text}");
            }
        }
        assert!(store.get().shortcuts.is_empty());
    }

    #[test]
    fn reassigning_clears_every_previous_holder() {
        let store = SettingsStore::default();
        store.set_shortcut("demo:a", Some("Mod+L".into())).unwrap();
        store.set_shortcut("demo:b", Some("Mod+L".into())).unwrap();

        assert_eq!(
            store.reassign_shortcut("demo:c", "Mod+L", vec!["demo:a".into(), "demo:b".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:a"), Some(None));
        assert_eq!(shortcut(&store, "demo:b"), Some(None));
        assert_eq!(shortcut(&store, "demo:c"), key("Mod+L"));
    }

    #[test]
    fn resetting_clears_every_previous_holder() {
        let store = SettingsStore::default();
        store.set_shortcut("demo:a", Some("Mod+Q".into())).unwrap();
        store.set_shortcut("demo:b", Some("Mod+Q".into())).unwrap();
        store
            .set_shortcut("app:quit", Some("Mod+Alt+Q".into()))
            .unwrap();

        assert_eq!(
            store.reset_shortcut("app:quit", vec!["demo:a".into(), "demo:b".into()]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "app:quit"), None);
        assert_eq!(shortcut(&store, "demo:a"), Some(None));
        assert_eq!(shortcut(&store, "demo:b"), Some(None));
    }

    #[test]
    fn reassigning_without_a_previous_holder_only_gives_the_key() {
        let store = SettingsStore::default();

        assert_eq!(
            store.reassign_shortcut("demo:quit", "Mod+L", vec![]),
            Ok(true)
        );

        assert_eq!(shortcut(&store, "demo:quit"), key("Mod+L"));
        assert_eq!(store.get().shortcuts.len(), 1);
    }

    #[test]
    fn a_blank_holder_is_invalid_and_changes_nothing() {
        let store = SettingsStore::default();
        store
            .set_shortcut("demo:logs", Some("Mod+L".into()))
            .unwrap();
        let before = store.get().shortcuts;

        for holders in [
            vec!["demo:logs".to_string(), "  ".to_string()],
            vec![String::new()],
        ] {
            let results = [
                store.reassign_shortcut("demo:quit", "Mod+L", holders.clone()),
                store.reset_shortcut("demo:quit", holders.clone()),
            ];
            for result in results {
                let err = result.unwrap_err();
                assert!(matches!(err, AppError::Invalid(_)), "{holders:?}: {err:?}");
            }
        }

        assert_eq!(store.get().shortcuts, before);
    }

    #[test]
    fn the_pages_key_edits_are_applied_as_asked() {
        let store = SettingsStore::default();
        store
            .set_shortcut("demo:logs", Some("Mod+L".into()))
            .unwrap();
        let apply = |json: serde_json::Value| {
            store.edit_shortcut(&serde_json::from_value::<KeyEdit>(json).unwrap())
        };

        assert_eq!(
            apply(serde_json::json!({
                "action": "set",
                "command": "demo:quit",
                "binding": "Mod+L",
                "takenFrom": ["demo:logs"],
            })),
            Ok(true)
        );
        assert_eq!(shortcut(&store, "demo:quit"), key("Mod+L"));
        assert_eq!(shortcut(&store, "demo:logs"), Some(None));

        assert_eq!(
            apply(serde_json::json!({ "action": "clear", "command": "demo:quit" })),
            Ok(true)
        );
        assert_eq!(shortcut(&store, "demo:quit"), Some(None));

        assert_eq!(
            apply(serde_json::json!({ "action": "reset", "command": "demo:quit" })),
            Ok(true)
        );
        assert_eq!(shortcut(&store, "demo:quit"), None);
        assert_eq!(shortcut(&store, "demo:logs"), Some(None));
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
                .set_shortcut("demo:quit", Some("Mod+Q".into()))
                .unwrap();
            store.set_shortcut("demo:logs", None).unwrap();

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
                .set_shortcut("demo:quit", Some("Mod+Q".into()))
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
                    "extraProfileDirs": [],
                    "recordUsage": true
                })
            );
            assert_eq!(keybindings, serde_json::json!({ "demo:quit": "Mod+Q" }));
        }

        #[test]
        fn an_unknown_top_level_setting_is_kept_when_a_change_is_saved() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("settings.json"),
                r#"{"appearance":"light","demoOption":{"level":2}}"#,
            )
            .unwrap();

            assert!(SettingsStore::open(dir.path()).set_appearance(Appearance::Dark));

            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap())
                    .unwrap();
            assert_eq!(saved["demoOption"], serde_json::json!({ "level": 2 }));
            assert_eq!(saved["appearance"], "dark");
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
        fn record_usage_survives_a_reopen() {
            let dir = temp_config_dir();
            SettingsStore::open(dir.path())
                .set_record_usage(false)
                .unwrap();

            assert!(!SettingsStore::open(dir.path()).get().record_usage);
        }

        #[test]
        fn record_usage_loads_from_the_file_and_defaults_to_on() {
            for (text, expected) in [
                (r#"{"recordUsage":false}"#, false),
                (r#"{"recordUsage":true}"#, true),
                (r#"{"recordUsage":"yes"}"#, true),
                (r#"{"recordUsage":null}"#, true),
                (r#"{"appearance":"light"}"#, true),
            ] {
                let dir = temp_config_dir();
                fs::write(dir.path().join("settings.json"), text).unwrap();

                let settings = SettingsStore::open(dir.path()).get();

                assert_eq!(settings.record_usage, expected, "{text}");
                assert!(corrupt_files(dir.path()).is_empty(), "{text}");
            }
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
                r#"{"demo:quit":"Mod+Q"}"#,
            )
            .unwrap();

            let settings = SettingsStore::open(dir.path()).get();

            assert_eq!(settings.appearance, Appearance::Default);
            assert_eq!(
                settings.shortcuts.get("demo:quit"),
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
                r#"{"demo:count":5,"  demo:logs ":"  Mod+L ","":"Mod+X","demo:blank":"   ","demo:none":null,"demo:list":["a"]}"#,
            )
            .unwrap();

            let shortcuts = SettingsStore::open(dir.path()).get().shortcuts;

            assert_eq!(
                serde_json::to_value(shortcuts).unwrap(),
                serde_json::json!({ "demo:logs": "Mod+L", "demo:none": null })
            );
        }

        #[test]
        fn a_tauri_notation_key_in_the_file_loads_normalised() {
            let dir = temp_config_dir();
            fs::write(
                dir.path().join("keybindings.json"),
                r#"{"demo:search":"CmdOrCtrl+Shift+K"}"#,
            )
            .unwrap();

            let shortcuts = SettingsStore::open(dir.path()).get().shortcuts;

            assert_eq!(
                serde_json::to_value(shortcuts).unwrap(),
                serde_json::json!({ "demo:search": "Mod+Shift+K" })
            );
        }

        #[test]
        fn a_stored_key_is_written_in_its_normalised_form() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store
                .set_shortcut("demo:search", Some("CmdOrCtrl+Shift+K".into()))
                .unwrap();

            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("keybindings.json")).unwrap())
                    .unwrap();

            assert_eq!(saved, serde_json::json!({ "demo:search": "Mod+Shift+K" }));
        }

        #[test]
        fn reassigning_from_several_holders_saves_them_all_cleared_together() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store.set_shortcut("demo:a", Some("Mod+L".into())).unwrap();
            store.set_shortcut("demo:b", Some("Mod+L".into())).unwrap();

            store
                .reassign_shortcut("demo:c", "Mod+L", vec!["demo:a".into(), "demo:b".into()])
                .unwrap();

            let saved: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("keybindings.json")).unwrap())
                    .unwrap();
            assert_eq!(
                saved,
                serde_json::json!({ "demo:a": null, "demo:b": null, "demo:c": "Mod+L" })
            );
            assert_eq!(SettingsStore::open(dir.path()).get(), store.get());
        }

        #[test]
        fn a_keybindings_file_that_is_no_object_is_moved_aside() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("keybindings.json"), r#"["Mod+Q"]"#).unwrap();

            assert!(SettingsStore::open(dir.path()).get().shortcuts.is_empty());
            let corrupt = corrupt_files(dir.path());
            assert_eq!(corrupt.len(), 1);
            assert!(corrupt[0].starts_with("keybindings.json."), "{corrupt:?}");
        }

        fn assert_reported_as_moved_aside(
            dir: &Path,
            reset: &[ResetFile],
            label: &str,
            file: &str,
        ) {
            assert_eq!(reset.len(), 1, "{reset:?}");
            assert_eq!(reset[0].label, label);
            assert_eq!(reset[0].file, file);
            let kept_as = &reset[0].kept_as;
            assert!(!kept_as.contains('/'), "{kept_as}");
            assert!(kept_as.starts_with(&format!("{file}.")), "{kept_as}");
            assert!(dir.join(kept_as).exists(), "{kept_as}");
        }

        #[test]
        fn a_broken_settings_file_is_reported_and_settings_load_as_defaults() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("settings.json"), "{ nope").unwrap();

            let store = SettingsStore::open(dir.path());

            assert_reported_as_moved_aside(
                dir.path(),
                store.reset_at_launch(),
                "Settings",
                "settings.json",
            );
            assert_eq!(store.get(), SettingsStore::default().get());
        }

        #[test]
        fn a_broken_keybindings_file_is_reported() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("keybindings.json"), "{ nope").unwrap();

            let store = SettingsStore::open(dir.path());

            assert_reported_as_moved_aside(
                dir.path(),
                store.reset_at_launch(),
                "Keyboard shortcuts",
                "keybindings.json",
            );
            assert!(store.get().shortcuts.is_empty());
        }

        #[test]
        fn missing_files_report_nothing() {
            let dir = temp_config_dir();

            assert!(SettingsStore::open(dir.path()).reset_at_launch().is_empty());
        }

        #[test]
        fn valid_files_report_nothing() {
            let dir = temp_config_dir();
            fs::write(dir.path().join("settings.json"), r#"{"appearance":"dark"}"#).unwrap();
            fs::write(
                dir.path().join("keybindings.json"),
                r#"{"demo:quit":"Mod+Q"}"#,
            )
            .unwrap();

            assert!(SettingsStore::open(dir.path()).reset_at_launch().is_empty());
            assert!(corrupt_files(dir.path()).is_empty());
        }

        #[test]
        fn a_reset_file_serializes_with_camel_case_fields() {
            let reset = ResetFile {
                label: "Settings".into(),
                file: "settings.json".into(),
                kept_as: "settings.json.1.corrupt".into(),
            };

            assert_eq!(
                serde_json::to_value(&reset).unwrap(),
                serde_json::json!({
                    "label": "Settings",
                    "file": "settings.json",
                    "keptAs": "settings.json.1.corrupt",
                })
            );
        }

        #[test]
        fn a_failed_shortcut_save_returns_an_error_and_keeps_the_old_value() {
            let dir = temp_config_dir();
            let store = SettingsStore::open(dir.path());
            store
                .set_shortcut("demo:quit", Some("Mod+Q".into()))
                .unwrap();
            chmod(dir.path(), 0o500);

            let result = store.set_shortcut("demo:quit", Some("Mod+W".into()));

            chmod(dir.path(), 0o700);
            assert_eq!(result.unwrap_err().kind(), crate::error::ErrorKind::Io);
            assert_eq!(shortcut(&store, "demo:quit"), key("Mod+Q"));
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
