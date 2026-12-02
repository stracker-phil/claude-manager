//! Every command the app can run now, for `claude-manager commands`.

use burrow_core::bus::CommandStatus;
use burrow_core::keys::binding_label;
use burrow_tauri::menu::{Plan, PlanOptions};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::bar::Lists;
use super::lists::{ListEntry, MenuList, MenuLists, entry};
use super::palette::MenuCommand;
use super::plan_now;
use crate::bus::Bus;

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

/// A list entry's title: the palette's label, else `<list> ▸ <entry>` ("Open Recent ▸ shop").
fn list_label(list: &MenuList, entry: &ListEntry) -> String {
    entry
        .palette_label
        .clone()
        .unwrap_or_else(|| format!("{} ▸ {}", list.title, entry.label))
}

fn enabled(commands: &dyn CommandStatus, id: &str) -> Option<bool> {
    (!id.starts_with(PAGE_PREFIX)).then(|| commands.is_enabled(id))
}

/// A key in the page's notation as the menu shows it: `Mod+Shift+K` → `⇧⌘K`.
fn display_key(key: Option<&str>) -> Option<String> {
    key.map(binding_label).filter(|label| !label.is_empty())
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

/// Every item of the planned bar (disabled ones too), the menus' lists and the Preview menu's sources among them,
/// in menu order.
fn menu_rows(plan: &Plan, lists: &Lists) -> Vec<MenuCommand> {
    plan.items()
        .map(|(menu, item)| MenuCommand {
            menu: menu.to_string(),
            label: entry(lists, &item.command).map_or_else(
                || item.label.clone(),
                |(list, entry)| list_label(list, entry),
            ),
            command: item.command.clone(),
            key: item.key.clone(),
            checked: item.check.then_some(item.checked),
        })
        .collect()
}

/// The bus's commands that aren't hidden, with their titles; a family as `<prefix><arg>`.
fn bus_rows(registry: &Bus, app: &AppHandle) -> Vec<(String, String)> {
    registry
        .list(app)
        .into_iter()
        .filter(|listed| !listed.hidden)
        .map(|listed| {
            let id = format!("{}{}", listed.id, listed.argument.unwrap_or_default());
            (id, listed.title.to_string())
        })
        .collect()
}

pub fn catalog(app: &AppHandle) -> Vec<CommandEntry> {
    let registry = app.state::<Bus>();
    let commands = registry.available(app);
    let plan = plan_now(app, PlanOptions::default());
    entries(
        menu_rows(&plan, &app.state::<MenuLists>().all()),
        bus_rows(&registry, app),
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

        fn is_checked(&self, _id: &str) -> bool {
            false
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
            row("Help", "Show Data Folder", "app:data", Some("Mod+K+L")),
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

    fn planned_rows(disabled: &'static [&'static str]) -> Vec<MenuCommand> {
        use crate::menu::bar::menus;
        use crate::menu::lists::{EntryKind, OPEN_RECENT, PROFILE};
        use crate::preview::PreviewLayer;
        use crate::store::settings::Shortcuts;

        let entry = |command: &str, label: &str, kind, palette_label: Option<&str>| ListEntry {
            command: command.into(),
            label: label.into(),
            kind,
            palette_label: palette_label.map(str::to_string),
        };
        let lists = vec![
            (
                &OPEN_RECENT,
                vec![entry(
                    "project:select:/w/shop",
                    "shop",
                    EntryKind::Plain,
                    None,
                )],
            ),
            (
                &PROFILE,
                vec![entry(
                    "profile:select:work",
                    "Work",
                    EntryKind::Check(true),
                    Some("Use Profile Work"),
                )],
            ),
        ];
        let layers = [PreviewLayer {
            key: "user".into(),
            label: "User".into(),
            icon: crate::list::Icon::User,
            amount: "1k".into(),
            on: false,
            turned_off: false,
            switched: false,
            hint: String::new(),
        }];
        let plan = burrow_tauri::menu::plan(
            &menus(&lists, &layers),
            &Status { disabled },
            &Shortcuts::new(),
        );
        menu_rows(&plan, &lists)
    }

    fn find<'a>(rows: &'a [MenuCommand], command: &str) -> &'a MenuCommand {
        rows.iter()
            .find(|row| row.command == command)
            .unwrap_or_else(|| panic!("{command} has no row"))
    }

    #[test]
    fn menu_rows_are_titled_from_the_plan_with_list_entries_by_list_label() {
        let rows = planned_rows(&[]);

        for (command, menu, title, checked) in [
            ("app:settings", crate::APP_NAME, "Settings…", None),
            (
                "preview:include:user",
                "Preview",
                "Include User",
                Some(false),
            ),
            ("preview:reset", "Preview", "Reset Preview", None),
            ("project:select:/w/shop", "File", "Open Recent ▸ shop", None),
            (
                "profile:select:work",
                "File",
                "Use Profile Work",
                Some(true),
            ),
        ] {
            let row = find(&rows, command);
            assert_eq!(
                (row.menu.as_str(), row.label.as_str(), row.checked),
                (menu, title, checked),
                "{command}"
            );
        }
    }

    #[test]
    fn menu_rows_keep_disabled_items_and_list_entries_without_a_key() {
        let rows = planned_rows(&["preview:reset"]);

        assert_eq!(find(&rows, "preview:reset").label, "Reset Preview");
        assert_eq!(find(&rows, "profile:select:work").key, None);
        assert_eq!(find(&rows, "project:select:/w/shop").key, None);
    }

    #[test]
    fn list_entries_are_titled_by_their_palette_label_else_by_list_and_entry() {
        let recent = ListEntry {
            command: "project:select:/w/shop".into(),
            label: "shop".into(),
            kind: crate::menu::lists::EntryKind::Check(true),
            palette_label: None,
        };
        let source = ListEntry {
            command: "page:go.source.user".into(),
            label: "User".into(),
            kind: crate::menu::lists::EntryKind::Plain,
            palette_label: Some("Go to Source User".into()),
        };

        assert_eq!(
            list_label(&crate::menu::lists::OPEN_RECENT, &recent),
            "Open Recent ▸ shop"
        );
        assert_eq!(
            list_label(&crate::menu::lists::SOURCE, &source),
            "Go to Source User"
        );
    }
}
