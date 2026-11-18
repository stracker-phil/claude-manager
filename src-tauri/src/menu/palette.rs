//! The menu bar's items as the command palette lists them (ADR 0031): the menus' lists (profiles, sources,
//! locations) and the session preview's sources among them.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use ts_rs::TS;

use super::keys::{binding, effective_accelerator};
use super::lists::{MenuLists, palette_rows, with_lists};
use super::preview::with_preview_sources;
use super::{Item, PALETTE, menu_items};
use crate::bus::{self, CommandStatus};
use crate::state::AppState;
use crate::store::settings::Shortcuts;

#[derive(Serialize, Clone, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct MenuCommand {
    /// The menu's title, the palette's section.
    pub menu: String,
    pub label: String,
    pub command: String,
    /// The key the menu item has now, in the page's notation (`Mod+Ctrl+S`).
    pub key: Option<String>,
    /// A check item's state: a source in the session preview, the open profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub checked: Option<bool>,
}

/// Every item of the menus `keep` takes, in menu order, with the owner's keys.
pub fn menu_rows(shortcuts: &Shortcuts, keep: impl Fn(&Item) -> bool) -> Vec<MenuCommand> {
    menu_items()
        .filter(|(_, item)| keep(item))
        .map(|(menu, item)| MenuCommand {
            menu: menu.to_string(),
            label: item.label.to_string(),
            command: item.command.to_string(),
            key: binding(effective_accelerator(item, shortcuts).as_deref()),
            checked: None,
        })
        .collect()
}

/// Every enabled item of the menus, in menu order, with the owner's keys; Command Palette… itself is left out.
pub fn listed(commands: &dyn CommandStatus, shortcuts: &Shortcuts) -> Vec<MenuCommand> {
    menu_rows(shortcuts, |item| {
        item.command != PALETTE.command && commands.is_enabled(item.command)
    })
}

/// The palette's rows: the enabled menu items, the lists' entries that have a palette row (a profile, a source, a
/// location) and the Preview menu's sources.
#[tauri::command]
pub fn menu_commands(app: AppHandle) -> Vec<MenuCommand> {
    let registry = app.state::<bus::Commands>();
    let state = app.state::<AppState>();
    let shortcuts = state.settings.get().shortcuts;
    let lists = app
        .state::<MenuLists>()
        .all()
        .into_iter()
        .map(|(list, entries)| (list, palette_rows(list, &entries)))
        .collect();
    with_preview_sources(
        with_lists(listed(&registry.available(&app), &shortcuts), lists),
        &state.preview.layers(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Knows these commands; enables all of them except the ones named as disabled.
    struct Status {
        known: &'static [&'static str],
        disabled: &'static [&'static str],
    }

    impl CommandStatus for Status {
        fn knows(&self, id: &str) -> bool {
            self.known.contains(&id)
        }

        fn is_enabled(&self, id: &str) -> bool {
            self.knows(id) && !self.disabled.contains(&id)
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
        "project:close",
        "page:view.focusPane.previous",
        "page:view.focusPane.next",
        "page:go.type.all",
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

    fn enabled(known: &'static [&'static str]) -> Status {
        Status {
            known,
            disabled: &[],
        }
    }

    fn overrides(command: &str, key: Option<&str>) -> Shortcuts {
        let mut shortcuts = Shortcuts::new();
        shortcuts.insert(command.to_string(), key.map(str::to_string));
        shortcuts
    }

    fn commands(listed: &[MenuCommand]) -> Vec<&str> {
        listed.iter().map(|item| item.command.as_str()).collect()
    }

    fn find<'a>(listed: &'a [MenuCommand], command: &str) -> &'a MenuCommand {
        listed
            .iter()
            .find(|item| item.command == command)
            .unwrap_or_else(|| panic!("{command} is not listed"))
    }

    #[test]
    fn the_first_item_is_settings_in_the_app_menu_with_its_key() {
        let listed = listed(&enabled(ALL), &Shortcuts::new());
        assert_eq!(
            listed[0],
            MenuCommand {
                menu: crate::APP_NAME.to_string(),
                label: "Settings…".to_string(),
                command: "app:settings".to_string(),
                key: Some("Mod+,".to_string()),
                checked: None,
            }
        );
    }

    #[test]
    fn every_enabled_item_is_listed_in_menu_order_without_the_command_palette_item() {
        let listed = listed(&enabled(ALL), &Shortcuts::new());
        assert_eq!(
            commands(&listed),
            [
                "app:settings",
                "app:quit",
                "page:item.new",
                "page:file.new",
                "project:open",
                "page:palette.projects",
                "project:close",
                "claude:launch",
                "window:close",
                "page:view.toggleSidebar",
                "page:view.focusPane.previous",
                "page:view.focusPane.next",
                "environment:reload",
                "page:history.back",
                "page:history.forward",
                "page:palette.goTo",
                "page:view.environment",
                "page:view.sessionPreview",
                "page:view.sources",
                "page:view.types",
                "page:view.files",
                "page:go.type.all",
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
    fn disabled_or_unknown_commands_are_left_out() {
        let listed = listed(
            &Status {
                known: &["app:settings", "app:logs", "window:close", "test:unrelated"],
                disabled: &["window:close"],
            },
            &Shortcuts::new(),
        );
        assert_eq!(commands(&listed), ["app:settings", "app:logs"]);
    }

    #[test]
    fn item_commands_stay_out_while_the_page_has_them_disabled() {
        let disabled = &[
            "page:item.edit",
            "page:item.save",
            "page:item.showChanges",
            "page:item.history",
            "page:item.new",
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
        ];

        let listed = listed(
            &Status {
                known: ALL,
                disabled,
            },
            &Shortcuts::new(),
        );

        let item_commands: Vec<&str> = commands(&listed)
            .into_iter()
            .filter(|command| command.starts_with("page:item."))
            .collect();
        assert_eq!(item_commands, Vec::<&str>::new());
        assert!(commands(&listed).contains(&"page:list.search"));
    }

    #[test]
    fn nothing_is_listed_when_no_command_is_enabled() {
        assert!(listed(&enabled(&[]), &Shortcuts::new()).is_empty());
    }

    #[test]
    fn keys_are_in_the_pages_notation() {
        let listed = listed(&enabled(ALL), &Shortcuts::new());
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
            ("page:list.search", Some("Mod+F")),
            ("page:view.environment", None),
            ("page:view.sessionPreview", Some("Mod+0")),
            ("page:view.sources", Some("Mod+1")),
            ("page:view.types", Some("Mod+2")),
            ("page:view.files", Some("Mod+3")),
            ("page:list.everySessionOnly", Some("Mod+Alt+A")),
            ("page:list.sortByCost", None),
            ("preview:reset", None),
            ("project:close", None),
            ("page:view.focusPane.previous", Some("Mod+Alt+ArrowLeft")),
            ("page:view.focusPane.next", Some("Mod+Alt+ArrowRight")),
            ("page:go.type.all", Some("Mod+Alt+0")),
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
            assert_eq!(find(&listed, command).key.as_deref(), key, "{command}");
        }
    }

    #[test]
    fn an_overridden_key_is_shown_in_the_pages_notation() {
        for (override_key, expected) in [
            ("Mod+Alt+P", "Mod+Alt+P"),
            ("cmd+shift+,", "Mod+Shift+,"),
            ("CmdOrCtrl+Ctrl+Up", "Mod+Ctrl+ArrowUp"),
            ("Ctrl+Esc", "Ctrl+Escape"),
        ] {
            let listed = listed(
                &enabled(ALL),
                &overrides("app:settings", Some(override_key)),
            );
            assert_eq!(
                find(&listed, "app:settings").key.as_deref(),
                Some(expected),
                "{override_key}"
            );
            assert_eq!(find(&listed, "app:quit").key.as_deref(), Some("Mod+Q"));
        }
    }

    #[test]
    fn a_null_override_shows_no_key() {
        let listed = listed(&enabled(ALL), &overrides("app:settings", None));
        assert_eq!(find(&listed, "app:settings").key, None);
    }

    #[test]
    fn an_override_menus_cannot_take_leaves_the_default_key() {
        let listed = listed(&enabled(ALL), &overrides("app:settings", Some("Q")));
        assert_eq!(find(&listed, "app:settings").key.as_deref(), Some("Mod+,"));
    }

    #[test]
    fn an_override_gives_a_key_to_an_item_without_one() {
        let listed = listed(&enabled(ALL), &overrides("app:logs", Some("Mod+Shift+G")));
        assert_eq!(
            find(&listed, "app:logs").key.as_deref(),
            Some("Mod+Shift+G")
        );
    }

    #[test]
    fn a_menu_command_serializes_with_camel_case_fields() {
        let with_key = MenuCommand {
            menu: "View".to_string(),
            label: "Toggle Sidebar".to_string(),
            command: "page:view.toggleSidebar".to_string(),
            key: Some("Mod+Ctrl+S".to_string()),
            checked: None,
        };
        let without_key = MenuCommand {
            key: None,
            ..with_key.clone()
        };

        assert_eq!(
            serde_json::to_value(&with_key).unwrap(),
            serde_json::json!({
                "menu": "View",
                "label": "Toggle Sidebar",
                "command": "page:view.toggleSidebar",
                "key": "Mod+Ctrl+S",
            })
        );
        assert_eq!(
            serde_json::to_value(&without_key).unwrap()["key"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn a_check_items_state_is_sent_as_checked_and_left_out_otherwise() {
        let source = MenuCommand {
            menu: "Preview".to_string(),
            label: "Include User".to_string(),
            command: "preview:include:user".to_string(),
            key: None,
            checked: Some(false),
        };
        let plain = MenuCommand {
            checked: None,
            ..source.clone()
        };

        assert_eq!(
            serde_json::to_value(&source).unwrap(),
            serde_json::json!({
                "menu": "Preview",
                "label": "Include User",
                "command": "preview:include:user",
                "key": null,
                "checked": false,
            })
        );
        assert!(
            serde_json::to_value(&plain)
                .unwrap()
                .get("checked")
                .is_none()
        );
    }

    #[test]
    fn reset_preview_is_listed_under_preview_only_while_it_is_enabled() {
        let listed_with = |disabled: &'static [&'static str]| {
            listed(
                &Status {
                    known: ALL,
                    disabled,
                },
                &Shortcuts::new(),
            )
        };

        let enabled_listing = listed_with(&[]);
        let disabled_listing = listed_with(&["preview:reset"]);

        let reset = find(&enabled_listing, "preview:reset");
        assert_eq!(
            (reset.menu.as_str(), reset.label.as_str(), reset.checked),
            ("Preview", "Reset Preview", None)
        );
        assert!(!commands(&disabled_listing).contains(&"preview:reset"));
    }
}
