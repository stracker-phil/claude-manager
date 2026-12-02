//! The status bar's key hints (ADR 0038): the main keys with their current binding, so a changed key shows.

use burrow_core::keys::{effective_binding, normalize};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use super::items::{FIND, GO_TO_ITEM, Item, KEYBOARD_SHORTCUTS, PALETTE};
use crate::state::AppState;
use crate::store::settings::Shortcuts;

/// A key with what it does, in the page's notation (`Mod+Shift+K`).
#[derive(Serialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct KeyHint {
    pub label: String,
    pub key: String,
    /// The command the key runs, for the hint's tooltip and click.
    pub command: String,
}

/// The hints in the order the status bar shows them.
const HINTS: [(&str, &Item); 4] = [
    ("Go to", &GO_TO_ITEM),
    ("Search", &FIND),
    ("Commands", &PALETTE),
    ("Shortcuts", &KEYBOARD_SHORTCUTS),
];

/// Every hint whose command has a key now, the owner's winning over the default; a hint whose key was removed goes
/// away.
pub fn hints(shortcuts: &Shortcuts) -> Vec<KeyHint> {
    HINTS
        .iter()
        .filter_map(|(label, item)| {
            let key = effective_binding(item.command, item.accelerator, shortcuts);
            key.and_then(normalize).map(|key| KeyHint {
                label: (*label).into(),
                key,
                command: item.command.into(),
            })
        })
        .collect()
}

#[tauri::command]
pub fn status_hints(app: AppHandle) -> Vec<KeyHint> {
    hints(&app.state::<AppState>().settings.get().shortcuts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overrides(command: &str, key: Option<&str>) -> Shortcuts {
        let mut shortcuts = Shortcuts::new();
        shortcuts.insert(command.to_string(), key.map(str::to_string));
        shortcuts
    }

    fn hint(label: &str, key: &str, command: &str) -> KeyHint {
        KeyHint {
            label: label.into(),
            key: key.into(),
            command: command.into(),
        }
    }

    fn defaults() -> Vec<KeyHint> {
        vec![
            hint("Go to", "Mod+P", "page:palette.goTo"),
            hint("Search", "Mod+F", "page:list.search"),
            hint("Commands", "Mod+K", "page:palette.open"),
            hint("Shortcuts", "Mod+Shift+K", "app:settings:shortcuts"),
        ]
    }

    #[test]
    fn the_default_hints_are_go_to_search_commands_and_shortcuts_in_that_order() {
        assert_eq!(hints(&Shortcuts::new()), defaults());
    }

    #[test]
    fn an_override_changes_the_key_of_its_hint_only() {
        let found = hints(&overrides("page:list.search", Some("Mod+Alt+F")));

        let mut expected = defaults();
        expected[1].key = "Mod+Alt+F".into();
        assert_eq!(found, expected);
    }

    #[test]
    fn a_removed_key_drops_its_hint() {
        let found = hints(&overrides("page:palette.open", None));

        let mut expected = defaults();
        expected.remove(2);
        assert_eq!(found, expected);
    }

    #[test]
    fn an_override_menus_cannot_take_still_wins() {
        let found = hints(&overrides("page:palette.goTo", Some("P")));

        let mut expected = defaults();
        expected[0].key = "P".into();
        assert_eq!(found, expected);
    }

    #[test]
    fn a_hint_serializes_with_the_names_the_page_reads() {
        assert_eq!(
            serde_json::to_value(hint("Search", "Mod+F", "page:list.search")).unwrap(),
            serde_json::json!({
                "label": "Search",
                "key": "Mod+F",
                "command": "page:list.search",
            })
        );
    }
}
