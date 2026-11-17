//! The menu bar's own items, each with the command it runs, grouped as the menus show them.

use crate::bus::CommandStatus;

/// A menu item that runs a command, with its key equivalent in Tauri's accelerator notation.
#[derive(Debug, PartialEq)]
pub struct Item {
    pub label: &'static str,
    pub command: &'static str,
    pub accelerator: Option<&'static str>,
}

const fn item(label: &'static str, command: &'static str, accelerator: &'static str) -> Item {
    Item {
        label,
        command,
        accelerator: Some(accelerator),
    }
}

const fn plain(label: &'static str, command: &'static str) -> Item {
    Item {
        label,
        command,
        accelerator: None,
    }
}

pub const SETTINGS: Item = item("Settings…", "app:settings", "CmdOrCtrl+,");
pub const QUIT: Item = item("Quit Claude Manager", "app:quit", "CmdOrCtrl+Q");
pub const CLOSE: Item = item("Close Window", "window:close", "CmdOrCtrl+W");
pub const TOGGLE_SIDEBAR: Item = item(
    "Toggle Sidebar",
    "page:view.toggleSidebar",
    "CmdOrCtrl+Ctrl+S",
);
pub const OPEN_PROJECT: Item = item("Open Project…", "project:open", "CmdOrCtrl+O");
pub const RELOAD: Item = item("Reload", "environment:reload", "CmdOrCtrl+R");
pub const PALETTE: Item = item("Command Palette…", "page:palette.open", "CmdOrCtrl+K");
pub const HELP: &[Item] = &[
    plain("Open Log Folder", "app:logs"),
    plain("Show Data Folder", "app:data"),
];

/// A menu's title and its own items, in the groups it splits with separators.
pub type MenuDef = (&'static str, &'static [&'static [Item]]);

/// macOS's standard items (About, Services, Hide, …) go around these: Settings above Services, Quit below Hide.
pub const APP_MENU: MenuDef = (crate::APP_NAME, &[&[SETTINGS], &[QUIT]]);
pub const FILE_MENU: MenuDef = ("File", &[&[OPEN_PROJECT], &[CLOSE]]);
/// Above macOS's Enter Full Screen.
pub const VIEW_MENU: MenuDef = ("View", &[&[TOGGLE_SIDEBAR], &[RELOAD], &[PALETTE]]);
pub const HELP_MENU: MenuDef = ("Help", &[HELP]);
pub const EDIT_TITLE: &str = "Edit";
pub const WINDOW_TITLE: &str = "Window";
/// Every menu with items of its own, in menu bar order (Edit and Window hold only standard items).
pub const MENUS: &[MenuDef] = &[APP_MENU, FILE_MENU, VIEW_MENU, HELP_MENU];

/// Every item with its menu's title, in menu bar order.
pub fn menu_items() -> impl Iterator<Item = (&'static str, &'static Item)> {
    MENUS.iter().flat_map(|(menu, groups)| {
        groups
            .iter()
            .flat_map(|items| items.iter())
            .map(move |item| (*menu, item))
    })
}

/// The groups as a menu shows them: only items of known commands, and no group left empty.
pub fn shown_groups(
    groups: &'static [&'static [Item]],
    commands: &dyn CommandStatus,
) -> Vec<Vec<&'static Item>> {
    groups
        .iter()
        .map(|items| {
            items
                .iter()
                .filter(|item| commands.knows(item.command))
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::{self, CommandBus};
    use tauri::AppHandle;

    struct Known(&'static [&'static str]);

    impl CommandStatus for Known {
        fn knows(&self, id: &str) -> bool {
            self.0.contains(&id)
        }

        fn is_enabled(&self, id: &str) -> bool {
            self.knows(id)
        }
    }

    const FIRST: Item = plain("First", "test:first");
    const SECOND: Item = plain("Second", "test:second");
    const THIRD: Item = plain("Third", "test:third");
    static GROUPS: &[&[Item]] = &[&[FIRST, SECOND], &[THIRD]];

    fn labels(groups: &[Vec<&Item>]) -> Vec<Vec<&'static str>> {
        groups
            .iter()
            .map(|group| group.iter().map(|item| item.label).collect())
            .collect()
    }

    fn all_items() -> Vec<&'static Item> {
        menu_items().map(|(_, item)| item).collect()
    }

    #[test]
    fn shown_groups_keep_every_item_when_all_commands_are_known() {
        let known = Known(&["test:first", "test:second", "test:third"]);
        assert_eq!(
            labels(&shown_groups(GROUPS, &known)),
            [vec!["First", "Second"], vec!["Third"]]
        );
    }

    #[test]
    fn shown_groups_leave_out_items_of_unknown_commands() {
        let known = Known(&["test:second", "test:third"]);
        assert_eq!(
            labels(&shown_groups(GROUPS, &known)),
            [vec!["Second"], vec!["Third"]]
        );
    }

    #[test]
    fn shown_groups_drop_a_group_left_without_items() {
        let known = Known(&["test:first"]);
        assert_eq!(labels(&shown_groups(GROUPS, &known)), [vec!["First"]]);
    }

    #[test]
    fn shown_groups_are_empty_when_no_command_is_known() {
        assert!(shown_groups(GROUPS, &Known(&[])).is_empty());
    }

    #[test]
    fn every_menu_item_runs_a_registered_command() {
        let mut bus = CommandBus::<AppHandle>::default();
        bus::register(&mut bus);

        for item in all_items() {
            assert!(bus.knows(item.command), "{}", item.command);
        }
    }

    #[test]
    fn every_accelerator_needs_command_or_control() {
        for item in all_items() {
            if let Some(accelerator) = item.accelerator {
                assert!(
                    accelerator.contains("CmdOrCtrl") || accelerator.contains("Ctrl"),
                    "{}: {accelerator}",
                    item.command
                );
            }
        }
    }

    #[test]
    fn no_two_items_share_an_accelerator() {
        let mut seen = std::collections::HashMap::new();
        for item in all_items() {
            if let Some(accelerator) = item.accelerator
                && let Some(other) = seen.insert(accelerator, item.command)
            {
                panic!("{accelerator}: {other} and {}", item.command);
            }
        }
    }

    #[test]
    fn page_items_are_only_the_sidebar_toggle_and_the_palette() {
        let mut page_commands: Vec<&str> = all_items()
            .into_iter()
            .map(|item| item.command)
            .filter(|command| command.starts_with("page:"))
            .collect();
        page_commands.sort_unstable();
        assert_eq!(
            page_commands,
            ["page:palette.open", "page:view.toggleSidebar"]
        );
    }

    #[test]
    fn quit_takes_its_default_key_here() {
        assert_eq!(QUIT.accelerator, Some("CmdOrCtrl+Q"));
    }

    #[test]
    fn the_menus_follow_the_menu_bar_order() {
        let titles: Vec<&str> = MENUS.iter().map(|(title, _)| *title).collect();
        assert_eq!(titles, [crate::APP_NAME, "File", "View", "Help"]);
    }

    #[test]
    fn the_items_follow_the_menu_bar_order() {
        let found: Vec<(&str, &str)> = menu_items()
            .map(|(menu, item)| (menu, item.command))
            .collect();
        assert_eq!(
            found,
            [
                (crate::APP_NAME, "app:settings"),
                (crate::APP_NAME, "app:quit"),
                ("File", "project:open"),
                ("File", "window:close"),
                ("View", "page:view.toggleSidebar"),
                ("View", "environment:reload"),
                ("View", "page:palette.open"),
                ("Help", "app:logs"),
                ("Help", "app:data"),
            ]
        );
    }
}
