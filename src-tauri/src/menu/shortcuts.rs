//! The menu items' keys for Settings → Shortcuts, and the check a new key passes before it is stored.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use super::keys::{binding, effective_accelerator, menu_combo};
use super::menu_items;
use crate::bus::{self, CommandStatus};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::settings::Shortcuts;

/// A menu item whose key the owner can change; keys in the page's notation (`Mod+Shift+K`).
#[derive(Serialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct MenuShortcut {
    pub menu: String,
    pub label: String,
    pub command: String,
    pub default_key: Option<String>,
    /// Effective key, including the owner's override.
    pub key: Option<String>,
}

/// Every item of a known command, enabled or not, in menu order.
pub fn listed(commands: &dyn CommandStatus, shortcuts: &Shortcuts) -> Vec<MenuShortcut> {
    menu_items()
        .filter(|(_, item)| commands.knows(item.command))
        .map(|(menu, item)| MenuShortcut {
            menu: menu.to_string(),
            label: item.label.to_string(),
            command: item.command.to_string(),
            default_key: binding(item.accelerator),
            key: binding(effective_accelerator(item, shortcuts).as_deref()),
        })
        .collect()
}

/// The key to store for a command: a menu item's key must have ⌘ or ⌃ and is stored normalized; any other
/// command's key (a page command's) is kept as the page recorded it.
pub fn checked(command: &str, key: Option<String>) -> AppResult<Option<String>> {
    key.map(|key| checked_key(command, key)).transpose()
}

pub fn checked_key(command: &str, key: String) -> AppResult<String> {
    let command = command.trim();
    if !menu_items().any(|(_, item)| item.command == command) {
        return Ok(key);
    }
    let combo = menu_combo(&key).ok_or_else(|| AppError::InvalidField {
        field: "shortcut".into(),
        message: "A menu shortcut needs ⌘ or ⌃ and a letter, digit or named key".into(),
    })?;
    Ok(combo.binding())
}

#[tauri::command]
pub fn menu_shortcuts(app: AppHandle) -> Vec<MenuShortcut> {
    let registry = app.state::<bus::Commands>();
    let shortcuts = app.state::<AppState>().settings.get().shortcuts;
    listed(&registry.available(&app), &shortcuts)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct KnownButDisabled(&'static [&'static str]);

    impl CommandStatus for KnownButDisabled {
        fn knows(&self, id: &str) -> bool {
            self.0.contains(&id)
        }

        fn is_enabled(&self, _id: &str) -> bool {
            false
        }
    }

    const ALL: &[&str] = &[
        "app:settings",
        "app:quit",
        "project:open",
        "window:close",
        "page:list.search",
        "page:view.toggleSidebar",
        "page:view.environment",
        "page:view.sessionPreview",
        "page:view.sources",
        "page:view.types",
        "page:view.files",
        "page:list.everySessionOnly",
        "page:list.sortByCost",
        "preview:reset",
        "environment:reload",
        "page:palette.open",
        "page:palette.projects",
        "page:palette.goTo",
        "claude:launch",
        "page:history.back",
        "page:history.forward",
        "page:go.type.claude-md",
        "page:go.type.rule",
        "page:go.type.skill",
        "page:go.type.agent",
        "page:go.type.command",
        "page:go.type.hook",
        "page:go.type.mcp-server",
        "page:go.type.output-style",
        "page:go.type.settings",
        "page:go.type.memory",
        "page:item.edit",
        "page:item.save",
        "page:item.showChanges",
        "page:item.history",
        "page:item.new",
        "page:file.new",
        "page:item.duplicate",
        "page:item.move",
        "page:item.rename",
        "page:item.convertToSkill",
        "page:item.outline",
        "page:item.showSource",
        "page:item.showWinner",
        "page:item.nextIssue",
        "page:item.revealInFinder",
        "page:item.copyPath",
        "app:settings:shortcuts",
        "app:logs",
        "app:data",
    ];

    fn overrides(command: &str, key: Option<&str>) -> Shortcuts {
        let mut shortcuts = Shortcuts::new();
        shortcuts.insert(command.to_string(), key.map(str::to_string));
        shortcuts
    }

    fn find<'a>(listed: &'a [MenuShortcut], command: &str) -> &'a MenuShortcut {
        listed
            .iter()
            .find(|item| item.command == command)
            .unwrap_or_else(|| panic!("{command} is not listed"))
    }

    fn keys(item: &MenuShortcut) -> (Option<&str>, Option<&str>) {
        (item.default_key.as_deref(), item.key.as_deref())
    }

    fn field_of(err: &AppError) -> Option<&str> {
        err.field().map(|f| f.path)
    }

    #[test]
    fn every_known_item_is_listed_in_menu_order_even_when_disabled() {
        let listed = listed(&KnownButDisabled(ALL), &Shortcuts::new());
        let commands: Vec<&str> = listed.iter().map(|item| item.command.as_str()).collect();
        assert_eq!(
            commands,
            [
                "app:settings",
                "app:quit",
                "page:item.new",
                "page:file.new",
                "project:open",
                "page:palette.projects",
                "claude:launch",
                "window:close",
                "page:view.toggleSidebar",
                "environment:reload",
                "page:palette.open",
                "page:history.back",
                "page:history.forward",
                "page:palette.goTo",
                "page:view.environment",
                "page:view.sessionPreview",
                "page:view.sources",
                "page:view.types",
                "page:view.files",
                "page:go.type.claude-md",
                "page:go.type.memory",
                "page:go.type.rule",
                "page:go.type.skill",
                "page:go.type.agent",
                "page:go.type.command",
                "page:go.type.hook",
                "page:go.type.mcp-server",
                "page:go.type.output-style",
                "page:go.type.settings",
                "page:list.search",
                "page:list.everySessionOnly",
                "page:list.sortByCost",
                "preview:reset",
                "page:item.edit",
                "page:item.save",
                "page:item.showChanges",
                "page:item.history",
                "page:item.duplicate",
                "page:item.move",
                "page:item.rename",
                "page:item.convertToSkill",
                "page:item.outline",
                "page:item.showSource",
                "page:item.showWinner",
                "page:item.nextIssue",
                "page:item.revealInFinder",
                "page:item.copyPath",
                "app:settings:shortcuts",
                "app:logs",
                "app:data",
            ]
        );
    }

    #[test]
    fn items_of_unknown_commands_are_left_out() {
        let listed = listed(
            &KnownButDisabled(&["app:logs", "test:unrelated"]),
            &Shortcuts::new(),
        );
        let commands: Vec<&str> = listed.iter().map(|item| item.command.as_str()).collect();
        assert_eq!(commands, ["app:logs"]);
    }

    #[test]
    fn an_item_lists_its_menu_label_and_command() {
        let listed = listed(&KnownButDisabled(ALL), &Shortcuts::new());
        assert_eq!(
            listed[0],
            MenuShortcut {
                menu: crate::APP_NAME.to_string(),
                label: "Settings…".to_string(),
                command: "app:settings".to_string(),
                default_key: Some("Mod+,".to_string()),
                key: Some("Mod+,".to_string()),
            }
        );
        let palette = find(&listed, "page:palette.open");
        assert_eq!(palette.menu, "View");
        assert_eq!(palette.label, "Command Palette…");
    }

    #[test]
    fn default_and_current_keys_are_in_the_pages_notation() {
        let listed = listed(&KnownButDisabled(ALL), &Shortcuts::new());
        for (command, key) in [
            ("app:settings", Some("Mod+,")),
            ("app:quit", Some("Mod+Q")),
            ("project:open", Some("Mod+O")),
            ("page:palette.projects", Some("Mod+Ctrl+P")),
            ("claude:launch", Some("Mod+Shift+L")),
            ("page:history.back", Some("Mod+[")),
            ("page:history.forward", Some("Mod+]")),
            ("page:palette.goTo", Some("Mod+P")),
            ("window:close", Some("Mod+W")),
            ("page:view.toggleSidebar", Some("Mod+Ctrl+S")),
            ("environment:reload", Some("Mod+R")),
            ("page:palette.open", Some("Mod+K")),
            ("page:list.search", Some("Mod+F")),
            ("page:view.environment", None),
            ("page:view.sessionPreview", Some("Mod+0")),
            ("page:view.sources", Some("Mod+1")),
            ("page:view.types", Some("Mod+2")),
            ("page:view.files", Some("Mod+3")),
            ("page:list.everySessionOnly", Some("Mod+Alt+A")),
            ("page:list.sortByCost", None),
            ("preview:reset", None),
            ("page:go.type.claude-md", Some("Mod+Alt+1")),
            ("page:go.type.memory", Some("Mod+Alt+2")),
            ("page:go.type.rule", Some("Mod+Alt+3")),
            ("page:go.type.skill", Some("Mod+Alt+4")),
            ("page:go.type.agent", Some("Mod+Alt+5")),
            ("page:go.type.command", Some("Mod+Alt+6")),
            ("page:go.type.hook", Some("Mod+Alt+7")),
            ("page:go.type.mcp-server", Some("Mod+Alt+8")),
            ("page:go.type.output-style", Some("Mod+Alt+9")),
            ("page:go.type.settings", None),
            ("page:item.edit", Some("Mod+E")),
            ("page:item.save", Some("Mod+S")),
            ("page:item.showChanges", Some("Mod+Shift+D")),
            ("page:item.history", None),
            ("page:item.new", Some("Mod+N")),
            ("page:file.new", Some("Mod+Alt+N")),
            ("page:item.duplicate", Some("Mod+D")),
            ("page:item.move", None),
            ("page:item.rename", None),
            ("page:item.convertToSkill", None),
            ("page:item.outline", None),
            ("page:item.showSource", Some("Mod+Alt+U")),
            ("page:item.showWinner", Some("Mod+J")),
            ("page:item.nextIssue", Some("Mod+'")),
            ("page:item.revealInFinder", Some("Mod+Alt+R")),
            ("page:item.copyPath", Some("Mod+Alt+C")),
            ("app:settings:shortcuts", Some("Mod+Shift+K")),
            ("app:logs", None),
            ("app:data", None),
        ] {
            assert_eq!(keys(find(&listed, command)), (key, key), "{command}");
        }
    }

    #[test]
    fn an_override_changes_the_current_key_and_keeps_the_default() {
        let listed = listed(
            &KnownButDisabled(ALL),
            &overrides("page:palette.open", Some("cmd+alt+p")),
        );
        assert_eq!(
            keys(find(&listed, "page:palette.open")),
            (Some("Mod+K"), Some("Mod+Alt+P"))
        );
        assert_eq!(
            keys(find(&listed, "app:settings")),
            (Some("Mod+,"), Some("Mod+,"))
        );
    }

    #[test]
    fn quit_can_be_rebound() {
        let listed = listed(
            &KnownButDisabled(ALL),
            &overrides("app:quit", Some("Mod+Shift+Q")),
        );
        assert_eq!(
            keys(find(&listed, "app:quit")),
            (Some("Mod+Q"), Some("Mod+Shift+Q"))
        );
    }

    #[test]
    fn a_null_override_leaves_no_current_key_and_keeps_the_default() {
        let listed = listed(&KnownButDisabled(ALL), &overrides("app:settings", None));
        assert_eq!(keys(find(&listed, "app:settings")), (Some("Mod+,"), None));
    }

    #[test]
    fn an_override_menus_cannot_take_shows_the_default_as_current() {
        let listed = listed(
            &KnownButDisabled(ALL),
            &overrides("app:settings", Some("Q")),
        );
        assert_eq!(
            keys(find(&listed, "app:settings")),
            (Some("Mod+,"), Some("Mod+,"))
        );
    }

    #[test]
    fn an_override_gives_a_key_to_an_item_without_a_default() {
        let listed = listed(
            &KnownButDisabled(ALL),
            &overrides("app:logs", Some("Ctrl+L")),
        );
        assert_eq!(keys(find(&listed, "app:logs")), (None, Some("Ctrl+L")));
    }

    #[test]
    fn a_menu_key_without_command_or_control_is_refused_as_a_shortcut_field() {
        for command in ["app:settings", "app:quit", "page:palette.open"] {
            for key in ["K", "Shift+K", "Alt+K", "Mod+Nope", "Mod+K+L", ""] {
                let err = checked(command, Some(key.to_string())).unwrap_err();
                assert_eq!(field_of(&err), Some("shortcut"), "{command} {key:?}");
            }
        }
    }

    #[test]
    fn a_menu_key_is_stored_normalized_to_the_pages_notation() {
        for (command, key, expected) in [
            ("app:settings", "cmd+shift+k", "Mod+Shift+K"),
            ("app:settings", "CmdOrCtrl+Shift+K", "Mod+Shift+K"),
            ("app:settings", "Mod+Shift+K", "Mod+Shift+K"),
            (
                "app:settings",
                "shift+ctrl+cmd+alt+x",
                "Mod+Ctrl+Alt+Shift+X",
            ),
            ("app:settings", "Cmd+Comma", "Mod+,"),
            ("app:settings", "Ctrl+Esc", "Ctrl+Escape"),
            ("app:quit", "cmd+q", "Mod+Q"),
        ] {
            assert_eq!(
                checked(command, Some(key.to_string())).unwrap(),
                Some(expected.to_string()),
                "{command} {key}"
            );
        }
    }

    #[test]
    fn the_command_is_matched_to_a_menu_item_after_trimming() {
        let err = checked(" app:settings ", Some("K".to_string())).unwrap_err();
        assert_eq!(field_of(&err), Some("shortcut"));
    }

    #[test]
    fn keys_of_page_commands_pass_through_as_recorded() {
        for key in ["K", "cmd+shift+k", "Alt+Down", "Mod+Nope", ""] {
            assert_eq!(
                checked("overview.open", Some(key.to_string())).unwrap(),
                Some(key.to_string()),
                "{key:?}"
            );
        }
    }

    #[test]
    fn no_key_passes_through_for_every_command() {
        for command in ["app:quit", "page:palette.open", "overview.open"] {
            assert_eq!(checked(command, None).unwrap(), None, "{command}");
        }
    }

    #[test]
    fn a_menu_shortcut_serializes_with_camel_case_fields() {
        let shortcut = MenuShortcut {
            menu: "View".to_string(),
            label: "Toggle Sidebar".to_string(),
            command: "page:view.toggleSidebar".to_string(),
            default_key: Some("Mod+Ctrl+S".to_string()),
            key: None,
        };
        assert_eq!(
            serde_json::to_value(&shortcut).unwrap(),
            serde_json::json!({
                "menu": "View",
                "label": "Toggle Sidebar",
                "command": "page:view.toggleSidebar",
                "defaultKey": "Mod+Ctrl+S",
                "key": null,
            })
        );
    }
}
