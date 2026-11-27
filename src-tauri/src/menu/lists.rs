//! The menus' lists that follow the open environment: File → Open Recent and Profile, Go → Source and Location.
//! Each is a submenu after a fixed item, kept up to date in place (`show`, ADR 0032); the palette and the CLI list
//! their entries where the submenu is (`with_lists`).

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::menu::{
    CheckMenuItemBuilder, IsMenuItem, Menu, MenuItemBuilder, MenuItemKind, Submenu, SubmenuBuilder,
};
use tauri::{AppHandle, Manager, Wry};

use super::items::{FILE_MENU, GO_MENU, MENUS};
use super::palette::MenuCommand;
use crate::environment::switching::CLOSE_PROJECT_COMMAND;
use crate::lock::MutexExt;

/// A submenu of entries that change with the environment.
#[derive(Debug, PartialEq, Eq)]
pub struct MenuList {
    pub id: &'static str,
    pub title: &'static str,
    pub menu: &'static str,
    /// The command of the item it follows.
    pub after: &'static str,
    /// A separator goes before it.
    pub separated: bool,
    /// The disabled item it shows while it has no entries.
    pub empty: &'static str,
}

pub const OPEN_RECENT: MenuList = MenuList {
    id: "menu:open-recent",
    title: "Open Recent",
    menu: FILE_MENU.0,
    after: "page:palette.projects",
    separated: false,
    empty: "No Recent Projects",
};
pub const PROFILE: MenuList = MenuList {
    id: "menu:profile",
    title: "Profile",
    menu: FILE_MENU.0,
    after: CLOSE_PROJECT_COMMAND,
    separated: true,
    empty: "No Profiles",
};
pub const SOURCE: MenuList = MenuList {
    id: "menu:go-source",
    title: "Source",
    menu: GO_MENU.0,
    after: "page:view.files",
    separated: true,
    empty: "No Sources",
};
pub const LOCATION: MenuList = MenuList {
    id: "menu:go-location",
    title: "Location",
    menu: GO_MENU.0,
    after: "page:view.files",
    separated: false,
    empty: "No Locations",
};
/// In the order they follow their items.
pub const LISTS: [&MenuList; 4] = [&OPEN_RECENT, &PROFILE, &SOURCE, &LOCATION];

/// A plain item, or a check item with its state (the open profile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Plain,
    Check(bool),
}

impl EntryKind {
    /// The state a check item has; none for a plain one.
    pub fn checked(self) -> Option<bool> {
        match self {
            EntryKind::Plain => None,
            EntryKind::Check(on) => Some(on),
        }
    }
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEntry {
    pub command: String,
    pub label: String,
    pub kind: EntryKind,
    /// The palette's row for it; entries without one stay out of the palette (recent projects are its `:` rows).
    pub palette_label: Option<String>,
}

/// The lists' entries as the menu bar shows them.
#[derive(Default)]
pub struct MenuLists {
    entries: Mutex<HashMap<&'static str, Vec<ListEntry>>>,
}

impl MenuLists {
    pub fn get(&self, list: &MenuList) -> Vec<ListEntry> {
        self.entries
            .lock_unpoisoned()
            .get(list.id)
            .cloned()
            .unwrap_or_default()
    }

    /// Every list with its entries, in `LISTS` order.
    pub fn all(&self) -> Vec<(&'static MenuList, Vec<ListEntry>)> {
        LISTS.iter().map(|list| (*list, self.get(list))).collect()
    }
}

fn entry_item(app: &AppHandle, entry: &ListEntry) -> tauri::Result<Box<dyn IsMenuItem<Wry>>> {
    Ok(match entry.kind {
        EntryKind::Check(on) => Box::new(
            CheckMenuItemBuilder::with_id(&entry.command, &entry.label)
                .checked(on)
                .build(app)?,
        ),
        EntryKind::Plain => {
            Box::new(MenuItemBuilder::with_id(&entry.command, &entry.label).build(app)?)
        }
    })
}

fn items(
    app: &AppHandle,
    list: &MenuList,
    entries: &[ListEntry],
) -> tauri::Result<Vec<Box<dyn IsMenuItem<Wry>>>> {
    if entries.is_empty() {
        let empty = MenuItemBuilder::with_id(format!("{}:empty", list.id), list.empty)
            .enabled(false)
            .build(app)?;
        return Ok(vec![Box::new(empty)]);
    }
    entries.iter().map(|entry| entry_item(app, entry)).collect()
}

/// The list's submenu with the entries it has now.
pub fn submenu(app: &AppHandle, list: &MenuList) -> tauri::Result<Submenu<Wry>> {
    let entries = app.state::<MenuLists>().get(list);
    let mut builder = SubmenuBuilder::with_id(app, list.id, list.title);
    for item in items(app, list, &entries)? {
        builder = builder.item(item.as_ref());
    }
    builder.build()
}

/// Keeps `entries` for `list` and shows them in its submenu. The submenu changes on the main thread, one update
/// after the other, with no lock held: from another thread every menu call waits for the main thread.
pub fn show(app: &AppHandle, list: &'static MenuList, entries: Vec<ListEntry>) {
    app.state::<MenuLists>()
        .entries
        .lock_unpoisoned()
        .insert(list.id, entries.clone());
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Err(e) = update(&handle, list, &entries) {
            log::warn!("Couldn't update the {} menu: {e}", list.title);
        }
    });
    if let Err(e) = queued {
        log::warn!("Couldn't queue the {} menu's update: {e}", list.title);
    }
}

fn find_submenu(menu: &Menu<Wry>, id: &str) -> tauri::Result<Option<Submenu<Wry>>> {
    let mut pending = menu.items()?;
    while let Some(item) = pending.pop() {
        if let MenuItemKind::Submenu(submenu) = item {
            if submenu.id().as_ref() == id {
                return Ok(Some(submenu));
            }
            pending.extend(submenu.items()?);
        }
    }
    Ok(None)
}

/// The same commands keep their items and only take the new labels and checks; others replace them.
fn update(app: &AppHandle, list: &MenuList, entries: &[ListEntry]) -> tauri::Result<()> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let Some(submenu) = find_submenu(&menu, list.id)? else {
        return Ok(());
    };
    let shown = submenu.items()?;
    if same_items(&shown, entries) {
        for (item, entry) in shown.iter().zip(entries) {
            set_entry(item, entry)?;
        }
        return Ok(());
    }
    for item in &shown {
        submenu.remove(item)?;
    }
    for item in items(app, list, entries)? {
        submenu.append(item.as_ref())?;
    }
    Ok(())
}

/// The item shows the entry's command as the same kind of item.
fn fits(item: &MenuItemKind<Wry>, entry: &ListEntry) -> bool {
    item.id().as_ref() == entry.command
        && matches!(
            (item, entry.kind),
            (MenuItemKind::Check(_), EntryKind::Check(_))
                | (MenuItemKind::MenuItem(_), EntryKind::Plain)
        )
}

fn same_items(shown: &[MenuItemKind<Wry>], entries: &[ListEntry]) -> bool {
    shown.len() == entries.len()
        && shown
            .iter()
            .zip(entries)
            .all(|(item, entry)| fits(item, entry))
}

/// Puts the entry's label and check on the item that `fits` it.
fn set_entry(item: &MenuItemKind<Wry>, entry: &ListEntry) -> tauri::Result<()> {
    match item {
        MenuItemKind::Check(check) => {
            check.set_text(&entry.label)?;
            check.set_checked(entry.kind == EntryKind::Check(true))
        }
        MenuItemKind::MenuItem(plain) => plain.set_text(&entry.label),
        _ => Ok(()),
    }
}

/// `listed` with each list's `rows` where its submenu is: after the item it follows (and the lists before it that
/// follow the same item), or at the end of its menu's rows when that item isn't listed.
pub fn with_lists(
    mut listed: Vec<MenuCommand>,
    lists: Vec<(&MenuList, Vec<MenuCommand>)>,
) -> Vec<MenuCommand> {
    let mut placed: HashMap<&str, usize> = HashMap::new();
    for (list, rows) in lists {
        let count = rows.len();
        let at = match listed.iter().position(|row| row.command == list.after) {
            Some(anchor) => anchor + 1 + placed.get(list.after).copied().unwrap_or(0),
            None => end_of_menu(&listed, list.menu),
        };
        listed.splice(at..at, rows);
        *placed.entry(list.after).or_default() += count;
    }
    listed
}

/// Where the rows of `menu` end: before the first row of a later menu.
fn end_of_menu(listed: &[MenuCommand], menu: &str) -> usize {
    let later: Vec<&str> = MENUS
        .iter()
        .map(|(title, _)| *title)
        .skip_while(|title| *title != menu)
        .skip(1)
        .collect();
    listed
        .iter()
        .position(|row| later.contains(&row.menu.as_str()))
        .unwrap_or(listed.len())
}

/// The palette's rows of a list: its entries with a palette label.
pub fn palette_rows(list: &MenuList, entries: &[ListEntry]) -> Vec<MenuCommand> {
    entries
        .iter()
        .filter_map(|entry| {
            entry.palette_label.as_ref().map(|label| MenuCommand {
                menu: list.menu.to_string(),
                label: label.clone(),
                command: entry.command.clone(),
                key: None,
                checked: entry.kind.checked(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::items::menu_items;

    fn row(menu: &str, command: &str) -> MenuCommand {
        MenuCommand {
            menu: menu.to_string(),
            label: command.to_string(),
            command: command.to_string(),
            key: None,
            checked: None,
        }
    }

    fn rows(menu: &str, commands: &[&str]) -> Vec<MenuCommand> {
        commands.iter().map(|command| row(menu, command)).collect()
    }

    fn commands(listed: &[MenuCommand]) -> Vec<&str> {
        listed.iter().map(|row| row.command.as_str()).collect()
    }

    fn entry(command: &str, kind: EntryKind, palette_label: Option<&str>) -> ListEntry {
        ListEntry {
            command: command.to_string(),
            label: command.to_string(),
            kind,
            palette_label: palette_label.map(str::to_string),
        }
    }

    fn listing() -> Vec<MenuCommand> {
        let mut listed = rows(
            "File",
            &[
                "page:palette.projects",
                CLOSE_PROJECT_COMMAND,
                "claude:launch",
            ],
        );
        listed.extend(rows("View", &["page:view.toggleSidebar"]));
        listed.extend(rows("Go", &["page:view.files", "page:go.type.skill"]));
        listed.extend(rows("Help", &["app:logs"]));
        listed
    }

    #[test]
    fn rows_go_after_the_item_their_list_follows() {
        let found = with_lists(
            listing(),
            vec![(&OPEN_RECENT, rows("File", &["project:select:/w/shop"]))],
        );

        assert_eq!(
            commands(&found),
            [
                "page:palette.projects",
                "project:select:/w/shop",
                CLOSE_PROJECT_COMMAND,
                "claude:launch",
                "page:view.toggleSidebar",
                "page:view.files",
                "page:go.type.skill",
                "app:logs",
            ]
        );
    }

    #[test]
    fn two_lists_after_the_same_item_keep_table_order() {
        let found = with_lists(
            listing(),
            vec![
                (&SOURCE, rows("Go", &["page:go.source.user"])),
                (
                    &LOCATION,
                    rows("Go", &["page:go.location.a", "page:go.location.b"]),
                ),
            ],
        );

        assert_eq!(
            commands(&found)[4..],
            [
                "page:view.files",
                "page:go.source.user",
                "page:go.location.a",
                "page:go.location.b",
                "page:go.type.skill",
                "app:logs",
            ]
        );
    }

    #[test]
    fn a_list_whose_item_is_not_listed_goes_to_the_end_of_its_menu() {
        let mut listed = listing();
        listed.retain(|row| row.command != CLOSE_PROJECT_COMMAND);

        let found = with_lists(
            listed,
            vec![(&PROFILE, rows("File", &["profile:select:/w/home/.claude"]))],
        );

        assert_eq!(
            commands(&found)[..5],
            [
                "page:palette.projects",
                "claude:launch",
                "profile:select:/w/home/.claude",
                "page:view.toggleSidebar",
                "page:view.files",
            ]
        );
    }

    #[test]
    fn a_list_at_the_end_with_no_later_menu_rows_goes_last() {
        let listed = rows("File", &["claude:launch"]);

        let found = with_lists(
            listed,
            vec![(&SOURCE, rows("Go", &["page:go.source.user"]))],
        );

        assert_eq!(commands(&found), ["claude:launch", "page:go.source.user"]);
    }

    #[test]
    fn lists_without_rows_change_nothing() {
        let found = with_lists(
            listing(),
            vec![
                (&OPEN_RECENT, Vec::new()),
                (&PROFILE, Vec::new()),
                (&SOURCE, Vec::new()),
                (&LOCATION, Vec::new()),
            ],
        );

        assert_eq!(found, listing());
    }

    #[test]
    fn lists_after_different_items_each_follow_their_own_item() {
        let found = with_lists(
            listing(),
            vec![
                (&OPEN_RECENT, rows("File", &["project:select:/w/shop"])),
                (&PROFILE, rows("File", &["profile:select:/w/home/.claude"])),
            ],
        );

        assert_eq!(
            commands(&found)[..5],
            [
                "page:palette.projects",
                "project:select:/w/shop",
                CLOSE_PROJECT_COMMAND,
                "profile:select:/w/home/.claude",
                "claude:launch",
            ]
        );
    }

    #[test]
    fn the_end_of_a_menu_is_before_the_first_row_of_a_later_menu() {
        let listed = listing();

        for (menu, expected) in [("File", 3), ("View", 4), ("Go", 6), ("Help", 7)] {
            assert_eq!(end_of_menu(&listed, menu), expected, "{menu}");
        }
    }

    #[test]
    fn the_end_of_a_menu_with_no_later_rows_is_the_end_of_the_listing() {
        let listed = rows("File", &["claude:launch", "window:close"]);
        assert_eq!(end_of_menu(&listed, "File"), 2);
        assert_eq!(end_of_menu(&[], "Go"), 0);
    }

    #[test]
    fn palette_rows_keep_only_entries_with_a_palette_label_and_carry_the_check() {
        let entries = [
            entry(
                "profile:select:/w/home/.claude",
                EntryKind::Check(true),
                Some("Switch to Profile Default"),
            ),
            entry("project:select:/w/shop", EntryKind::Check(false), None),
            entry(
                "page:go.source.user",
                EntryKind::Plain,
                Some("Go to Source User"),
            ),
        ];

        assert_eq!(
            palette_rows(&PROFILE, &entries),
            [
                MenuCommand {
                    menu: "File".into(),
                    label: "Switch to Profile Default".into(),
                    command: "profile:select:/w/home/.claude".into(),
                    key: None,
                    checked: Some(true),
                },
                MenuCommand {
                    menu: "File".into(),
                    label: "Go to Source User".into(),
                    command: "page:go.source.user".into(),
                    key: None,
                    checked: None,
                },
            ]
        );
    }

    #[test]
    fn a_list_without_entries_has_no_palette_rows() {
        assert_eq!(palette_rows(&SOURCE, &[]), Vec::<MenuCommand>::new());
    }

    #[test]
    fn a_plain_entry_has_no_check_state_and_a_check_entry_has_its_own() {
        assert_eq!(EntryKind::Plain.checked(), None);
        assert_eq!(EntryKind::Check(true).checked(), Some(true));
        assert_eq!(EntryKind::Check(false).checked(), Some(false));
    }

    #[test]
    fn the_lists_start_empty_and_are_listed_in_table_order() {
        let lists = MenuLists::default();

        let all = lists.all();

        assert_eq!(
            all.iter().map(|(list, _)| list.id).collect::<Vec<_>>(),
            [
                "menu:open-recent",
                "menu:profile",
                "menu:go-source",
                "menu:go-location"
            ]
        );
        assert!(all.iter().all(|(_, entries)| entries.is_empty()));
    }

    #[test]
    fn a_lists_kept_entries_are_returned_for_that_list_only() {
        let lists = MenuLists::default();
        let kept = vec![entry(
            "project:select:/w/shop",
            EntryKind::Check(true),
            None,
        )];
        lists
            .entries
            .lock_unpoisoned()
            .insert(OPEN_RECENT.id, kept.clone());

        assert_eq!(lists.get(&OPEN_RECENT), kept);
        assert_eq!(lists.get(&PROFILE), Vec::new());
    }

    #[test]
    fn every_list_follows_an_item_of_its_own_menu() {
        for list in LISTS {
            assert!(
                menu_items().any(|(menu, item)| menu == list.menu && item.command == list.after),
                "{}",
                list.id
            );
        }
    }

    #[test]
    fn the_lists_have_distinct_ids() {
        let mut ids: Vec<&str> = LISTS.iter().map(|list| list.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), LISTS.len());
    }
}
