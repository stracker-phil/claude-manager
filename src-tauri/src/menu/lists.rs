//! The menus' lists that follow the open environment: File → Open Recent and Profile, Go → Source and Location.
//! Each is a submenu after a fixed item (`Submenu` with an id, so Burrow's `MenuBar` refills it in place, ADR
//! 0032); the palette and the CLI title their entries from here (`entry`).

use std::collections::HashMap;
use std::sync::Mutex;

use burrow_tauri::menu::{Entry, Item, Submenu};

use super::items::{FILE_MENU, GO_MENU};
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

    /// Keeps `entries` for `list`; the next `menu::refresh` shows them.
    pub fn set(&self, list: &MenuList, entries: Vec<ListEntry>) {
        self.entries.lock_unpoisoned().insert(list.id, entries);
    }

    /// Every list with its entries, in `LISTS` order.
    pub fn all(&self) -> Vec<(&'static MenuList, Vec<ListEntry>)> {
        LISTS.iter().map(|list| (*list, self.get(list))).collect()
    }
}

/// The list's submenu: its entries without keys (the open one checked), or its empty line.
pub fn submenu(list: &MenuList, entries: &[ListEntry]) -> Submenu {
    let items = entries.iter().map(|entry| {
        let item = Item::new(&entry.label, &entry.command).no_key();
        Entry::from(match entry.kind {
            EntryKind::Check(on) => item.checked(on),
            EntryKind::Plain => item,
        })
    });
    Submenu::new(list.id, list.title, items).empty(list.empty)
}

/// The list and entry that run `command`, for the palette's and the CLI's titles of a list's items.
pub fn entry<'a>(
    lists: &'a [(&'static MenuList, Vec<ListEntry>)],
    command: &str,
) -> Option<(&'static MenuList, &'a ListEntry)> {
    lists.iter().find_map(|(list, entries)| {
        entries
            .iter()
            .find(|entry| entry.command == command)
            .map(|entry| (*list, entry))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::items::menu_items;

    fn entry(command: &str, kind: EntryKind, palette_label: Option<&str>) -> ListEntry {
        ListEntry {
            command: command.to_string(),
            label: command.to_string(),
            kind,
            palette_label: palette_label.map(str::to_string),
        }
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
        lists.set(&OPEN_RECENT, kept.clone());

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
