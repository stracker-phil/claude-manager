//! Every command the app can run now, for `claude-manager commands`.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::keys::Combo;
use super::lists::{ListEntry, MenuList, MenuLists, with_lists};
use super::palette::{MenuCommand, menu_rows};
use super::preview::with_preview_sources;
use crate::bus::{self, CommandStatus};
use crate::state::AppState;

const PAGE_PREFIX: &str = "page:";

/// The reply to `commands`, one per command.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CommandEntry {
    pub id: String,
    pub title: String,
    /// The menu that has it; none for a command without a menu item.
    pub menu: Option<String>,
    /// Its key as the menu shows it (`⇧⌘K`).
    pub key: Option<String>,
    /// Whether it can run now; none for the window's own commands (`page:`), which the page enables.
    pub enabled: Option<bool>,
}

/// A list's entries as rows: the palette's label, else `<list> ▸ <entry>` ("Open Recent ▸ shop").
fn list_rows(list: &MenuList, entries: Vec<ListEntry>) -> Vec<MenuCommand> {
    entries
        .into_iter()
        .map(|entry| MenuCommand {
            menu: list.menu.to_string(),
            label: entry
                .palette_label
                .unwrap_or_else(|| format!("{} ▸ {}", list.title, entry.label)),
            command: entry.command,
            key: None,
            checked: entry.kind.checked(),
        })
        .collect()
}

fn enabled(commands: &dyn CommandStatus, id: &str) -> Option<bool> {
    (!id.starts_with(PAGE_PREFIX)).then(|| commands.is_enabled(id))
}

/// A key in the page's notation as the menu shows it: `Mod+Shift+K` → `⇧⌘K`.
fn display_key(key: Option<&str>) -> Option<String> {
    key.and_then(Combo::parse).map(|combo| combo.label())
}

/// Menu rows first, then the bus commands no row already lists.
fn entries(
    rows: Vec<MenuCommand>,
    others: Vec<(String, String)>,
    commands: &dyn CommandStatus,
) -> Vec<CommandEntry> {
    let mut listed: Vec<CommandEntry> = rows
        .into_iter()
        .map(|row| {
            let enabled = enabled(commands, &row.command);
            CommandEntry {
                id: row.command,
                title: row.label,
                menu: Some(row.menu),
                key: display_key(row.key.as_deref()),
                enabled,
            }
        })
        .collect();
    for (id, title) in others {
        if !listed.iter().any(|entry| entry.id == id) {
            let enabled = enabled(commands, &id);
            listed.push(CommandEntry {
                id,
                title,
                menu: None,
                key: None,
                enabled,
            });
        }
    }
    listed
}

/// Every menu item of a known command (disabled ones too), the menus' lists and the Preview menu's sources, in
/// menu order.
fn menu_rows_with_lists(app: &AppHandle, commands: &dyn CommandStatus) -> Vec<MenuCommand> {
    let state = app.state::<AppState>();
    let shortcuts = state.settings.get().shortcuts;
    let lists = app
        .state::<MenuLists>()
        .all()
        .into_iter()
        .map(|(list, entries)| (list, list_rows(list, entries)))
        .collect();
    with_preview_sources(
        with_lists(
            menu_rows(&shortcuts, |item| commands.knows(item.command)),
            lists,
        ),
        &state.preview.layers(),
    )
}

/// The bus's visible commands with their titles.
fn bus_rows(registry: &bus::Commands) -> Vec<(String, String)> {
    registry
        .visible()
        .into_iter()
        .map(|(id, info)| (id, info.title.to_string()))
        .collect()
}

pub fn catalog(app: &AppHandle) -> Vec<CommandEntry> {
    let registry = app.state::<bus::Commands>();
    let commands = registry.available(app);
    entries(
        menu_rows_with_lists(app, &commands),
        bus_rows(&registry),
        &commands,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Status {
        disabled: &'static [&'static str],
    }

    impl CommandStatus for Status {
        fn knows(&self, _id: &str) -> bool {
            true
        }

        fn is_enabled(&self, id: &str) -> bool {
            !self.disabled.contains(&id)
        }
    }

    fn row(menu: &str, label: &str, command: &str, key: Option<&str>) -> MenuCommand {
        MenuCommand {
            menu: menu.to_string(),
            label: label.to_string(),
            command: command.to_string(),
            key: key.map(str::to_string),
            checked: None,
        }
    }

    fn other(id: &str, title: &str) -> (String, String) {
        (id.to_string(), title.to_string())
    }

    fn available() -> Status {
        Status { disabled: &[] }
    }

    #[test]
    fn a_menu_row_becomes_an_entry_with_its_menu_and_key_as_the_menu_shows_it() {
        let rows = vec![row(
            "Help",
            "Keyboard Shortcuts…",
            "app:settings:shortcuts",
            Some("Mod+Shift+K"),
        )];

        assert_eq!(
            entries(rows, Vec::new(), &available()),
            [CommandEntry {
                id: "app:settings:shortcuts".into(),
                title: "Keyboard Shortcuts…".into(),
                menu: Some("Help".into()),
                key: Some("⇧⌘K".into()),
                enabled: Some(true),
            }]
        );
    }

    #[test]
    fn a_row_without_a_key_or_with_an_unreadable_one_has_no_key() {
        let rows = vec![
            row("Help", "Open Log Folder", "app:logs", None),
            row("Help", "Show Data Folder", "app:data", Some("Mod+Nope")),
        ];

        let found = entries(rows, Vec::new(), &available());

        assert_eq!(
            found.iter().map(|e| e.key.clone()).collect::<Vec<_>>(),
            [None, None]
        );
    }

    #[test]
    fn window_commands_have_no_enabled_state_and_disabled_ones_say_so() {
        let rows = vec![
            row("File", "Switch Project…", "page:palette.projects", None),
            row("File", "Close Project", "project:close", None),
            row("File", "Open Project…", "project:open", None),
        ];
        let status = Status {
            disabled: &["project:close", "page:palette.projects"],
        };

        let found = entries(rows, Vec::new(), &status);

        assert_eq!(
            found
                .iter()
                .map(|e| (e.id.as_str(), e.enabled))
                .collect::<Vec<_>>(),
            [
                ("page:palette.projects", None),
                ("project:close", Some(false)),
                ("project:open", Some(true)),
            ]
        );
    }

    #[test]
    fn bus_commands_without_a_menu_row_follow_the_rows_without_a_menu_or_key() {
        let rows = vec![row("File", "Open Project…", "project:open", Some("Mod+O"))];
        let others = vec![
            other("claude:launch", "Launch Claude Code"),
            other("page:", "Window Action"),
        ];

        let found = entries(rows, others, &available());

        assert_eq!(
            found[1..],
            [
                CommandEntry {
                    id: "claude:launch".into(),
                    title: "Launch Claude Code".into(),
                    menu: None,
                    key: None,
                    enabled: Some(true),
                },
                CommandEntry {
                    id: "page:".into(),
                    title: "Window Action".into(),
                    menu: None,
                    key: None,
                    enabled: None,
                },
            ]
        );
    }

    #[test]
    fn a_bus_command_a_row_already_lists_is_not_listed_twice() {
        let rows = vec![row("File", "Open Project…", "project:open", Some("Mod+O"))];
        let others = vec![
            other("project:open", "Open Project…"),
            other("app:logs", "Open Log Folder"),
        ];

        let found = entries(rows, others, &available());

        assert_eq!(
            found.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["project:open", "app:logs"]
        );
        assert_eq!(found[0].menu.as_deref(), Some("File"));
    }

    #[test]
    fn a_disabled_bus_command_without_a_row_is_listed_as_unavailable() {
        let status = Status {
            disabled: &["claude:launch"],
        };

        let found = entries(
            Vec::new(),
            vec![other("claude:launch", "Launch Claude Code")],
            &status,
        );

        assert_eq!(found[0].enabled, Some(false));
    }

    #[test]
    fn an_entry_serializes_with_camel_case_fields() {
        let entry = CommandEntry {
            id: "app:logs".into(),
            title: "Open Log Folder".into(),
            menu: None,
            key: None,
            enabled: Some(true),
        };

        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            serde_json::json!({
                "id": "app:logs",
                "title": "Open Log Folder",
                "menu": null,
                "key": null,
                "enabled": true,
            })
        );
    }

    #[test]
    fn list_entries_become_rows_titled_by_their_palette_label_else_by_list_and_entry() {
        let entries = vec![
            ListEntry {
                command: "project:select:/w/shop".into(),
                label: "shop".into(),
                kind: crate::menu::lists::EntryKind::Check(true),
                palette_label: None,
            },
            ListEntry {
                command: "page:go.source.user".into(),
                label: "User".into(),
                kind: crate::menu::lists::EntryKind::Plain,
                palette_label: Some("Go to Source User".into()),
            },
        ];

        let open_recent = list_rows(&crate::menu::lists::OPEN_RECENT, vec![entries[0].clone()]);
        let source = list_rows(&crate::menu::lists::SOURCE, vec![entries[1].clone()]);

        assert_eq!(
            open_recent,
            [MenuCommand {
                menu: "File".into(),
                label: "Open Recent ▸ shop".into(),
                command: "project:select:/w/shop".into(),
                key: None,
                checked: Some(true),
            }]
        );
        assert_eq!(
            source,
            [MenuCommand {
                menu: "Go".into(),
                label: "Go to Source User".into(),
                command: "page:go.source.user".into(),
                key: None,
                checked: None,
            }]
        );
    }
}
