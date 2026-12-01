//! The menu bar's own items, each with the command it runs, grouped as the menus show them.

use crate::bus::CommandStatus;
use crate::scan::TYPES as TYPE_TABLE;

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
/// Keyboard focus to the pane before or after the one that has it: the sidebar, the list, the detail.
pub const FOCUS_PANES: &[Item] = &[
    item(
        "Focus Previous Pane",
        "page:view.focusPane.previous",
        "CmdOrCtrl+Alt+Left",
    ),
    item(
        "Focus Next Pane",
        "page:view.focusPane.next",
        "CmdOrCtrl+Alt+Right",
    ),
];
/// Back and forward through the window's selections.
pub const HISTORY: &[Item] = &[
    item("Back", "page:history.back", "CmdOrCtrl+BracketLeft"),
    item("Forward", "page:history.forward", "CmdOrCtrl+BracketRight"),
];
/// The palette narrowed to the items (`@`).
pub const GO_TO_ITEM: Item = item("Go to Item…", "page:palette.goTo", "CmdOrCtrl+P");
pub const ENVIRONMENT: Item = plain("Environment", "page:view.environment");
pub const SESSION_PREVIEW: Item =
    item("Session Preview", "page:view.sessionPreview", "CmdOrCtrl+0");
pub const SOURCES: Item = item("Sources", "page:view.sources", "CmdOrCtrl+1");
pub const TYPES: Item = item("Types", "page:view.types", "CmdOrCtrl+2");
pub const FILES: Item = item("Files", "page:view.files", "CmdOrCtrl+3");
pub const EVERY_SESSION_ONLY: Item = item(
    "Every Session Only",
    "page:list.everySessionOnly",
    "CmdOrCtrl+Alt+A",
);
pub const SORT_BY_COST: Item = plain("Sort by Cost", "page:list.sortByCost");
pub const FIND: Item = item("Find…", "page:list.search", "CmdOrCtrl+F");
const GO_TYPE: &str = "page:go.type.";

/// The type id a Go command names: `page:go.type.skill` → `skill`.
const fn type_id(command: &'static str) -> &'static str {
    let (_, id) = command.as_bytes().split_at(GO_TYPE.len());
    match core::str::from_utf8(id) {
        Ok(id) => id,
        Err(_) => panic!("a Go command ends in a type id"),
    }
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut index = 0;
    while index < a.len() {
        if a[index] != b[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// The plural of the type a Go command names, from the type table.
const fn plural_of(command: &'static str) -> &'static str {
    let id = type_id(command);
    let mut index = 0;
    while index < TYPE_TABLE.len() {
        if same(TYPE_TABLE[index].id, id) {
            return TYPE_TABLE[index].plural;
        }
        index += 1;
    }
    panic!("a Go command names a type of the type table")
}

/// The Go item of a type, titled with its plural.
const fn jump(command: &'static str, accelerator: &'static str) -> Item {
    item(plural_of(command), command, accelerator)
}

/// Go → Types mode at All Types, then at each type in the type table's order; the first nine types have a key.
pub const TYPE_JUMPS: &[Item] = &[
    item("All Types", "page:go.type.all", "CmdOrCtrl+Alt+0"),
    jump("page:go.type.claude-md", "CmdOrCtrl+Alt+1"),
    jump("page:go.type.memory", "CmdOrCtrl+Alt+2"),
    jump("page:go.type.rule", "CmdOrCtrl+Alt+3"),
    jump("page:go.type.skill", "CmdOrCtrl+Alt+4"),
    jump("page:go.type.agent", "CmdOrCtrl+Alt+5"),
    jump("page:go.type.command", "CmdOrCtrl+Alt+6"),
    jump("page:go.type.hook", "CmdOrCtrl+Alt+7"),
    jump("page:go.type.mcp-server", "CmdOrCtrl+Alt+8"),
    jump("page:go.type.output-style", "CmdOrCtrl+Alt+9"),
    plain(plural_of("page:go.type.settings"), "page:go.type.settings"),
];
/// Editing the selected row; the page enables them (Edit while reading an editable row, Save and Show Changes
/// while editing, Show History… while reading a file's row).
pub const ITEM_EDIT: &[Item] = &[
    item("Edit", "page:item.edit", "CmdOrCtrl+E"),
    item("Save", "page:item.save", "CmdOrCtrl+S"),
    item("Show Changes", "page:item.showChanges", "CmdOrCtrl+Shift+D"),
    plain("Show History…", "page:item.history"),
];
/// New items and files; the page opens their sheets.
pub const NEW: &[Item] = &[
    item("New Item…", "page:item.new", "CmdOrCtrl+N"),
    item("New File…", "page:file.new", "CmdOrCtrl+Alt+N"),
];
/// Whole-file operations on the selected item; the page opens their sheets, Rust says why one can't be done.
pub const ITEM_FILE_OPS: &[Item] = &[
    item("Duplicate", "page:item.duplicate", "CmdOrCtrl+D"),
    plain("Move…", "page:item.move"),
    plain("Rename…", "page:item.rename"),
    plain("Convert to Skill", "page:item.convertToSkill"),
    plain("Remove…", "page:item.remove"),
    plain("Uninstall Plugin…", "page:plugin.uninstall"),
];
/// The selected row's reading actions; the page enables them (an item or file with a path is selected, Next Issue
/// while the shown item has issues).
pub const ITEM_VIEW: &[Item] = &[
    plain("Outline", "page:item.outline"),
    item("Show Source", "page:item.showSource", "CmdOrCtrl+Alt+U"),
    item("Go to Winning Item", "page:item.showWinner", "CmdOrCtrl+J"),
    item("Next Issue", "page:item.nextIssue", "CmdOrCtrl+Quote"),
];
pub const ITEM_FILE: &[Item] = &[
    item(
        "Reveal in Finder",
        "page:item.revealInFinder",
        "CmdOrCtrl+Alt+R",
    ),
    item("Copy Path", "page:item.copyPath", "CmdOrCtrl+Alt+C"),
];
pub const OPEN_PROJECT: Item = item("Open Project…", "project:open", "CmdOrCtrl+O");
/// Back to the profile alone.
pub const CLOSE_PROJECT: Item = plain(
    "Close Project",
    crate::environment::switching::CLOSE_PROJECT_COMMAND,
);
/// The palette narrowed to the recent projects (`:`).
pub const SWITCH_PROJECT: Item = item(
    "Switch Project…",
    "page:palette.projects",
    "CmdOrCtrl+Ctrl+P",
);
pub const LAUNCH_CLAUDE: Item = item(
    "Launch Claude Code",
    crate::terminal::commands::LAUNCH_COMMAND,
    "CmdOrCtrl+Shift+L",
);
pub const RELOAD: Item = item("Reload", "environment:reload", "CmdOrCtrl+R");
pub const PALETTE: Item = item("Command Palette…", "page:palette.open", "CmdOrCtrl+K");
/// Settings → Shortcuts, from the status bar's hint as from the menu.
pub const KEYBOARD_SHORTCUTS: Item = item(
    "Keyboard Shortcuts…",
    "app:settings:shortcuts",
    "CmdOrCtrl+Shift+K",
);
pub const HELP: &[Item] = &[
    plain("Open Log Folder", "app:logs"),
    plain("Show Data Folder", "app:data"),
];

/// A menu's title and its own items, in the groups it splits with separators.
pub type MenuDef = (&'static str, &'static [&'static [Item]]);

/// macOS's standard items (About, Services, Hide, …) go around these: Settings above Services, Quit below Hide.
pub const APP_MENU: MenuDef = (crate::APP_NAME, &[&[SETTINGS], &[QUIT]]);
/// File → Open Recent follows Switch Project…, Profile gets its own group after Close Project (`menu::lists`).
pub const FILE_MENU: MenuDef = (
    "File",
    &[
        NEW,
        &[OPEN_PROJECT, SWITCH_PROJECT, CLOSE_PROJECT],
        &[LAUNCH_CLAUDE],
        &[CLOSE],
    ],
);
/// macOS's standard editing items only.
pub const EDIT_MENU: MenuDef = ("Edit", &[]);
/// The window's panes, Reload and the palette, above macOS's Enter Full Screen; what the list shows lives in Go
/// and List.
pub const VIEW_MENU: MenuDef = (
    "View",
    &[&[TOGGLE_SIDEBAR], FOCUS_PANES, &[RELOAD], &[PALETTE]],
);
/// Go → Source and Location follow Files in a group of their own (`menu::lists`).
pub const GO_MENU: MenuDef = (
    "Go",
    &[
        HISTORY,
        &[GO_TO_ITEM],
        &[ENVIRONMENT, SESSION_PREVIEW, SOURCES, TYPES, FILES],
        TYPE_JUMPS,
    ],
);
pub const LIST_MENU: MenuDef = ("List", &[&[FIND, EVERY_SESSION_ONLY, SORT_BY_COST]]);
/// Puts every source back into the session preview as the environment has it.
pub const RESET_PREVIEW: Item = plain("Reset Preview", crate::preview::commands::RESET_COMMAND);
/// The session preview's sources (`menu::preview`, one "Include <source>" per source) above Reset Preview.
pub const PREVIEW_MENU: MenuDef = ("Preview", &[&[RESET_PREVIEW]]);
/// What the selected item or file offers: editing it, its file operations, then reading it.
pub const ITEM_MENU: MenuDef = ("Item", &[ITEM_EDIT, ITEM_FILE_OPS, ITEM_VIEW, ITEM_FILE]);
/// macOS's standard window items only.
pub const WINDOW_MENU: MenuDef = ("Window", &[]);
pub const HELP_MENU: MenuDef = ("Help", &[&[KEYBOARD_SHORTCUTS], HELP]);
/// Every menu in menu bar order; the bar is built from this list.
pub const MENUS: &[MenuDef] = &[
    APP_MENU,
    FILE_MENU,
    EDIT_MENU,
    VIEW_MENU,
    GO_MENU,
    LIST_MENU,
    PREVIEW_MENU,
    ITEM_MENU,
    WINDOW_MENU,
    HELP_MENU,
];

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
    fn page_items_are_the_windows_own_commands() {
        let page_commands: Vec<&str> = all_items()
            .into_iter()
            .map(|item| item.command)
            .filter(|command| command.starts_with("page:"))
            .collect();
        assert_eq!(
            page_commands,
            [
                "page:item.new",
                "page:file.new",
                "page:palette.projects",
                "page:view.toggleSidebar",
                "page:view.focusPane.previous",
                "page:view.focusPane.next",
                "page:palette.open",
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
                "page:item.edit",
                "page:item.save",
                "page:item.showChanges",
                "page:item.history",
                "page:item.duplicate",
                "page:item.move",
                "page:item.rename",
                "page:item.convertToSkill",
                "page:item.remove",
                "page:plugin.uninstall",
                "page:item.outline",
                "page:item.showSource",
                "page:item.showWinner",
                "page:item.nextIssue",
                "page:item.revealInFinder",
                "page:item.copyPath",
            ]
        );
    }

    #[test]
    fn the_view_menu_holds_the_sidebar_toggle_pane_focus_reload_and_the_palette() {
        let view: Vec<(&str, Option<&str>)> = menu_items()
            .filter(|(menu, _)| *menu == "View")
            .map(|(_, item)| (item.label, item.accelerator))
            .collect();
        assert_eq!(
            view,
            [
                ("Toggle Sidebar", Some("CmdOrCtrl+Ctrl+S")),
                ("Focus Previous Pane", Some("CmdOrCtrl+Alt+Left")),
                ("Focus Next Pane", Some("CmdOrCtrl+Alt+Right")),
                ("Reload", Some("CmdOrCtrl+R")),
                ("Command Palette…", Some("CmdOrCtrl+K")),
            ]
        );
    }

    #[test]
    fn the_go_menu_starts_with_history_go_to_item_then_the_pages_and_modes() {
        let go: Vec<(&str, Option<&str>)> = menu_items()
            .filter(|(menu, _)| *menu == "Go")
            .map(|(_, item)| (item.label, item.accelerator))
            .take(8)
            .collect();
        assert_eq!(
            go,
            [
                ("Back", Some("CmdOrCtrl+BracketLeft")),
                ("Forward", Some("CmdOrCtrl+BracketRight")),
                ("Go to Item…", Some("CmdOrCtrl+P")),
                ("Environment", None),
                ("Session Preview", Some("CmdOrCtrl+0")),
                ("Sources", Some("CmdOrCtrl+1")),
                ("Types", Some("CmdOrCtrl+2")),
                ("Files", Some("CmdOrCtrl+3")),
            ]
        );
    }

    #[test]
    fn the_go_menu_jumps_to_all_types_then_each_type_with_a_key_for_the_first_nine() {
        let go: Vec<(&str, &str, Option<&str>)> = menu_items()
            .filter(|(menu, _)| *menu == "Go")
            .skip(8)
            .map(|(_, item)| (item.label, item.command, item.accelerator))
            .collect();
        assert_eq!(
            go,
            [
                ("All Types", "page:go.type.all", Some("CmdOrCtrl+Alt+0")),
                (
                    "Context Files",
                    "page:go.type.claude-md",
                    Some("CmdOrCtrl+Alt+1")
                ),
                ("Memory", "page:go.type.memory", Some("CmdOrCtrl+Alt+2")),
                ("Rules", "page:go.type.rule", Some("CmdOrCtrl+Alt+3")),
                ("Skills", "page:go.type.skill", Some("CmdOrCtrl+Alt+4")),
                ("Agents", "page:go.type.agent", Some("CmdOrCtrl+Alt+5")),
                ("Commands", "page:go.type.command", Some("CmdOrCtrl+Alt+6")),
                ("Hooks", "page:go.type.hook", Some("CmdOrCtrl+Alt+7")),
                (
                    "MCP Servers",
                    "page:go.type.mcp-server",
                    Some("CmdOrCtrl+Alt+8")
                ),
                (
                    "Output Styles",
                    "page:go.type.output-style",
                    Some("CmdOrCtrl+Alt+9")
                ),
                ("Settings Files", "page:go.type.settings", None),
            ]
        );
    }

    #[test]
    fn the_file_menu_makes_new_things_opens_and_closes_projects_and_launches_claude_above_close() {
        let (title, groups) = FILE_MENU;

        let shown: Vec<Vec<(&str, &str, Option<&str>)>> = groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|item| (item.label, item.command, item.accelerator))
                    .collect()
            })
            .collect();
        assert_eq!(title, "File");
        assert_eq!(
            shown,
            [
                vec![
                    ("New Item…", "page:item.new", Some("CmdOrCtrl+N")),
                    ("New File…", "page:file.new", Some("CmdOrCtrl+Alt+N")),
                ],
                vec![
                    ("Open Project…", "project:open", Some("CmdOrCtrl+O")),
                    (
                        "Switch Project…",
                        "page:palette.projects",
                        Some("CmdOrCtrl+Ctrl+P")
                    ),
                    ("Close Project", "project:close", None),
                ],
                vec![(
                    "Launch Claude Code",
                    "claude:launch",
                    Some("CmdOrCtrl+Shift+L")
                )],
                vec![("Close Window", "window:close", Some("CmdOrCtrl+W"))],
            ]
        );
    }

    #[test]
    fn the_list_menu_holds_find_and_the_two_list_switches() {
        let list: Vec<(&str, &str, Option<&str>)> = menu_items()
            .filter(|(menu, _)| *menu == "List")
            .map(|(_, item)| (item.label, item.command, item.accelerator))
            .collect();
        assert_eq!(
            list,
            [
                ("Find…", "page:list.search", Some("CmdOrCtrl+F")),
                (
                    "Every Session Only",
                    "page:list.everySessionOnly",
                    Some("CmdOrCtrl+Alt+A")
                ),
                ("Sort by Cost", "page:list.sortByCost", None),
            ]
        );
    }

    #[test]
    fn the_item_menu_splits_editing_file_operations_reading_and_file_actions_with_their_keys() {
        let (title, groups) = ITEM_MENU;

        let shown: Vec<Vec<(&str, &str, Option<&str>)>> = groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|item| (item.label, item.command, item.accelerator))
                    .collect()
            })
            .collect();
        assert_eq!(title, "Item");
        assert_eq!(
            shown,
            [
                vec![
                    ("Edit", "page:item.edit", Some("CmdOrCtrl+E")),
                    ("Save", "page:item.save", Some("CmdOrCtrl+S")),
                    (
                        "Show Changes",
                        "page:item.showChanges",
                        Some("CmdOrCtrl+Shift+D")
                    ),
                    ("Show History…", "page:item.history", None),
                ],
                vec![
                    ("Duplicate", "page:item.duplicate", Some("CmdOrCtrl+D")),
                    ("Move…", "page:item.move", None),
                    ("Rename…", "page:item.rename", None),
                    ("Convert to Skill", "page:item.convertToSkill", None),
                    ("Remove…", "page:item.remove", None),
                    ("Uninstall Plugin…", "page:plugin.uninstall", None),
                ],
                vec![
                    ("Outline", "page:item.outline", None),
                    (
                        "Show Source",
                        "page:item.showSource",
                        Some("CmdOrCtrl+Alt+U")
                    ),
                    (
                        "Go to Winning Item",
                        "page:item.showWinner",
                        Some("CmdOrCtrl+J")
                    ),
                    ("Next Issue", "page:item.nextIssue", Some("CmdOrCtrl+Quote")),
                ],
                vec![
                    (
                        "Reveal in Finder",
                        "page:item.revealInFinder",
                        Some("CmdOrCtrl+Alt+R")
                    ),
                    ("Copy Path", "page:item.copyPath", Some("CmdOrCtrl+Alt+C")),
                ],
            ]
        );
    }

    #[test]
    fn edit_and_window_have_no_items_of_their_own() {
        for title in ["Edit", "Window"] {
            assert!(menu_items().all(|(menu, _)| menu != title), "{title}");
        }
    }

    #[test]
    fn quit_takes_its_default_key_here() {
        assert_eq!(QUIT.accelerator, Some("CmdOrCtrl+Q"));
    }

    #[test]
    fn the_menus_follow_the_menu_bar_order() {
        let titles: Vec<&str> = MENUS.iter().map(|(title, _)| *title).collect();
        assert_eq!(
            titles,
            [
                crate::APP_NAME,
                "File",
                "Edit",
                "View",
                "Go",
                "List",
                "Preview",
                "Item",
                "Window",
                "Help"
            ]
        );
    }

    #[test]
    fn the_preview_menu_holds_reset_preview_without_a_key_between_list_and_item() {
        let preview: Vec<(&str, &str, Option<&str>)> = menu_items()
            .filter(|(menu, _)| *menu == "Preview")
            .map(|(_, item)| (item.label, item.command, item.accelerator))
            .collect();
        assert_eq!(preview, [("Reset Preview", "preview:reset", None)]);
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
                ("File", "page:item.new"),
                ("File", "page:file.new"),
                ("File", "project:open"),
                ("File", "page:palette.projects"),
                ("File", "project:close"),
                ("File", "claude:launch"),
                ("File", "window:close"),
                ("View", "page:view.toggleSidebar"),
                ("View", "page:view.focusPane.previous"),
                ("View", "page:view.focusPane.next"),
                ("View", "environment:reload"),
                ("View", "page:palette.open"),
                ("Go", "page:history.back"),
                ("Go", "page:history.forward"),
                ("Go", "page:palette.goTo"),
                ("Go", "page:view.environment"),
                ("Go", "page:view.sessionPreview"),
                ("Go", "page:view.sources"),
                ("Go", "page:view.types"),
                ("Go", "page:view.files"),
                ("Go", "page:go.type.all"),
                ("Go", "page:go.type.claude-md"),
                ("Go", "page:go.type.memory"),
                ("Go", "page:go.type.rule"),
                ("Go", "page:go.type.skill"),
                ("Go", "page:go.type.agent"),
                ("Go", "page:go.type.command"),
                ("Go", "page:go.type.hook"),
                ("Go", "page:go.type.mcp-server"),
                ("Go", "page:go.type.output-style"),
                ("Go", "page:go.type.settings"),
                ("List", "page:list.search"),
                ("List", "page:list.everySessionOnly"),
                ("List", "page:list.sortByCost"),
                ("Preview", "preview:reset"),
                ("Item", "page:item.edit"),
                ("Item", "page:item.save"),
                ("Item", "page:item.showChanges"),
                ("Item", "page:item.history"),
                ("Item", "page:item.duplicate"),
                ("Item", "page:item.move"),
                ("Item", "page:item.rename"),
                ("Item", "page:item.convertToSkill"),
                ("Item", "page:item.remove"),
                ("Item", "page:plugin.uninstall"),
                ("Item", "page:item.outline"),
                ("Item", "page:item.showSource"),
                ("Item", "page:item.showWinner"),
                ("Item", "page:item.nextIssue"),
                ("Item", "page:item.revealInFinder"),
                ("Item", "page:item.copyPath"),
                ("Help", "app:settings:shortcuts"),
                ("Help", "app:logs"),
                ("Help", "app:data"),
            ]
        );
    }

    #[test]
    fn the_help_menu_opens_with_keyboard_shortcuts_above_the_log_and_data_folders() {
        let (title, groups) = HELP_MENU;

        let shown: Vec<Vec<(&str, &str, Option<&str>)>> = groups
            .iter()
            .map(|group| {
                group
                    .iter()
                    .map(|item| (item.label, item.command, item.accelerator))
                    .collect()
            })
            .collect();
        assert_eq!(title, "Help");
        assert_eq!(
            shown,
            [
                vec![(
                    "Keyboard Shortcuts…",
                    "app:settings:shortcuts",
                    Some("CmdOrCtrl+Shift+K")
                )],
                vec![
                    ("Open Log Folder", "app:logs", None),
                    ("Show Data Folder", "app:data", None),
                ],
            ]
        );
    }
}
