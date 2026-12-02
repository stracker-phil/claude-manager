//! The menu bar as Burrow's table: the app's own items (`items`), the lists after their items (`lists`), the
//! Preview menu's sources (`preview`) and macOS's standard items around them.

use burrow_tauri::menu::{Entry, MenuSpec, Native};

use super::items::{
    self, APP_MENU, EDIT_MENU, MENUS, MenuDef, PREVIEW_MENU, VIEW_MENU, WINDOW_MENU,
};
use super::lists::{self, LISTS, ListEntry, MenuList};
use super::preview::source_entries;
use crate::preview::PreviewLayer;

/// The lists with their entries, in `LISTS` order (`MenuLists::all`).
pub type Lists = [(&'static MenuList, Vec<ListEntry>)];

/// Every menu in menu bar order, with the lists' entries and the session preview's sources as they are now.
pub fn menus(lists: &Lists, layers: &[PreviewLayer]) -> Vec<MenuSpec> {
    MENUS
        .iter()
        .map(|menu| MenuSpec::new(menu.0, entries(*menu, lists, layers)))
        .collect()
}

fn entries((title, groups): MenuDef, lists: &Lists, layers: &[PreviewLayer]) -> Vec<Entry> {
    let own = || grouped(groups, lists);
    if title == APP_MENU.0 {
        return app_entries(lists);
    }
    if title == EDIT_MENU.0 {
        return vec![
            Native::Undo.into(),
            Native::Redo.into(),
            Entry::Separator,
            Native::Cut.into(),
            Native::Copy.into(),
            Native::Paste.into(),
            Native::SelectAll.into(),
        ];
    }
    if title == WINDOW_MENU.0 {
        return vec![
            Native::Minimize.into(),
            Native::Maximize.into(),
            Entry::Separator,
            Native::BringAllToFront.into(),
        ];
    }
    if title == PREVIEW_MENU.0 {
        let mut entries = source_entries(layers);
        entries.push(Entry::Separator);
        entries.extend(own());
        return entries;
    }
    let mut entries = own();
    if title == VIEW_MENU.0 {
        entries.extend([Entry::Separator, Native::Fullscreen.into()]);
    }
    entries
}

/// About, Settings above Services, Hide, Quit below it.
fn app_entries(lists: &Lists) -> Vec<Entry> {
    let (above, below) = APP_MENU.1.split_at(1);
    let mut entries = vec![Native::About.into(), Entry::Separator];
    entries.extend(grouped(above, lists));
    entries.extend([
        Entry::Separator,
        Native::Services.into(),
        Entry::Separator,
        Native::Hide.into(),
        Native::HideOthers.into(),
        Native::ShowAll.into(),
        Entry::Separator,
    ]);
    entries.extend(grouped(below, lists));
    entries
}

/// The groups with a separator between each two, each item followed by the lists that come after it.
fn grouped(groups: &[&[items::Item]], lists: &Lists) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        if index > 0 {
            entries.push(Entry::Separator);
        }
        for item in *group {
            entries.push(bar_item(item).into());
            entries.extend(lists_after(item.command, lists));
        }
    }
    entries
}

fn bar_item(item: &items::Item) -> burrow_tauri::menu::Item {
    let bar = burrow_tauri::menu::Item::new(item.label, item.command);
    match item.accelerator {
        Some(key) => bar.key(key),
        None => bar,
    }
}

fn lists_after(command: &str, lists: &Lists) -> Vec<Entry> {
    let mut entries = Vec::new();
    for list in LISTS.iter().filter(|list| list.after == command) {
        if list.separated {
            entries.push(Entry::Separator);
        }
        let shown = lists
            .iter()
            .find(|(kept, _)| kept.id == list.id)
            .map_or(&[][..], |(_, entries)| entries.as_slice());
        entries.push(lists::submenu(list, shown).into());
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::list::Icon;
    use crate::menu::lists::{EntryKind, LOCATION, OPEN_RECENT, PROFILE, SOURCE};
    use burrow_tauri::menu::Submenu;

    fn menu(menus: &[MenuSpec], title: &str) -> Vec<Entry> {
        menus
            .iter()
            .find(|menu| menu.title == title)
            .unwrap_or_else(|| panic!("{title} is not a menu"))
            .entries
            .clone()
    }

    fn shape(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| match entry {
                Entry::Item(item) => item.command.clone(),
                Entry::Separator => "-".to_string(),
                Entry::Native(native, _) => format!("{native:?}"),
                Entry::Submenu(submenu) => format!("▸{}", submenu.title),
                Entry::Placeholder(text) => format!("({text})"),
            })
            .collect()
    }

    fn submenu(entries: &[Entry], id: &str) -> Submenu {
        entries
            .iter()
            .find_map(|entry| match entry {
                Entry::Submenu(submenu) if submenu.id == id => Some(submenu.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id} is not a submenu"))
    }

    fn list_entry(command: &str, label: &str, kind: EntryKind) -> ListEntry {
        ListEntry {
            command: command.to_string(),
            label: label.to_string(),
            kind,
            palette_label: None,
        }
    }

    fn layer(key: &str, label: &str, on: bool) -> PreviewLayer {
        PreviewLayer {
            key: key.to_string(),
            label: label.to_string(),
            icon: Icon::User,
            amount: "1k".to_string(),
            on,
            turned_off: false,
            switched: false,
            hint: String::new(),
        }
    }

    #[test]
    fn the_menus_follow_the_menu_bar_order() {
        let titles: Vec<String> = menus(&[], &[]).into_iter().map(|menu| menu.title).collect();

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
    fn the_app_menu_puts_settings_above_services_and_quit_below_hide() {
        assert_eq!(
            shape(&menu(&menus(&[], &[]), crate::APP_NAME)),
            [
                "About",
                "-",
                "app:settings",
                "-",
                "Services",
                "-",
                "Hide",
                "HideOthers",
                "ShowAll",
                "-",
                "app:quit",
            ]
        );
    }

    #[test]
    fn edit_and_window_hold_only_the_native_items() {
        let menus = menus(&[], &[]);

        assert_eq!(
            shape(&menu(&menus, "Edit")),
            ["Undo", "Redo", "-", "Cut", "Copy", "Paste", "SelectAll"]
        );
        assert_eq!(
            shape(&menu(&menus, "Window")),
            ["Minimize", "Maximize", "-", "BringAllToFront"]
        );
    }

    #[test]
    fn the_view_menu_ends_with_the_native_full_screen_item() {
        assert_eq!(
            shape(&menu(&menus(&[], &[]), "View")),
            [
                "page:view.toggleSidebar",
                "-",
                "page:view.focusPane.previous",
                "page:view.focusPane.next",
                "-",
                "environment:reload",
                "-",
                "page:palette.open",
                "-",
                "Fullscreen",
            ]
        );
    }

    #[test]
    fn open_recent_follows_switch_project_and_profile_has_its_own_group_after_close_project() {
        assert_eq!(
            shape(&menu(&menus(&[], &[]), "File")),
            [
                "page:item.new",
                "page:file.new",
                "-",
                "project:open",
                "page:palette.projects",
                "▸Open Recent",
                "project:close",
                "-",
                "▸Profile",
                "-",
                "claude:launch",
                "-",
                "window:close",
            ]
        );
    }

    #[test]
    fn source_and_location_follow_files_in_a_group_of_their_own() {
        let go = shape(&menu(&menus(&[], &[]), "Go"));

        let files = go.iter().position(|id| id == "page:view.files").unwrap();
        assert_eq!(
            go[files..files + 5],
            ["page:view.files", "-", "▸Source", "▸Location", "-"]
        );
        assert_eq!(go[files + 5], "page:go.type.all");
    }

    #[test]
    fn an_empty_list_shows_its_placeholder() {
        let menus = menus(&[], &[]);
        let file = menu(&menus, "File");
        let go = menu(&menus, "Go");

        for (entries, list) in [
            (&file, &OPEN_RECENT),
            (&file, &PROFILE),
            (&go, &SOURCE),
            (&go, &LOCATION),
        ] {
            let shown = submenu(entries, list.id);
            assert_eq!(shown.entries, Vec::<Entry>::new(), "{}", list.id);
            assert_eq!(shown.empty.as_deref(), Some(list.empty), "{}", list.id);
        }
    }

    #[test]
    fn list_entries_carry_no_key_and_are_checked_where_the_list_says() {
        let lists = vec![
            (
                &PROFILE,
                vec![
                    list_entry("profile:select:work", "Work", EntryKind::Check(true)),
                    list_entry("profile:select:play", "Play", EntryKind::Check(false)),
                ],
            ),
            (
                &SOURCE,
                vec![list_entry("page:go.source.user", "User", EntryKind::Plain)],
            ),
        ];
        let menus = menus(&lists, &[]);

        let profile = submenu(&menu(&menus, "File"), PROFILE.id);
        let source = submenu(&menu(&menus, "Go"), SOURCE.id);

        assert_eq!(
            profile.entries,
            [
                Entry::from(
                    burrow_tauri::menu::Item::new("Work", "profile:select:work")
                        .no_key()
                        .checked(true)
                ),
                Entry::from(
                    burrow_tauri::menu::Item::new("Play", "profile:select:play")
                        .no_key()
                        .checked(false)
                ),
            ]
        );
        assert_eq!(
            source.entries,
            [Entry::from(
                burrow_tauri::menu::Item::new("User", "page:go.source.user").no_key()
            )]
        );
    }

    #[test]
    fn the_preview_menu_has_its_caption_and_unkeyed_include_items_above_reset() {
        let layers = [
            layer("user", "User", true),
            layer("project", "Project", false),
        ];
        let preview = menu(&menus(&[], &layers), "Preview");

        assert_eq!(
            shape(&preview),
            [
                "(Preview a New Session With)",
                "preview:include:user",
                "preview:include:project",
                "-",
                "preview:reset",
            ]
        );
        assert_eq!(
            preview[1..3],
            [
                Entry::from(
                    burrow_tauri::menu::Item::new("Include User", "preview:include:user")
                        .checked(true)
                        .no_key()
                ),
                Entry::from(
                    burrow_tauri::menu::Item::new("Include Project", "preview:include:project")
                        .checked(false)
                        .no_key()
                ),
            ]
        );
    }

    #[test]
    fn the_preview_menu_without_sources_keeps_the_caption_above_reset() {
        assert_eq!(
            shape(&menu(&menus(&[], &[]), "Preview")),
            ["(Preview a New Session With)", "-", "preview:reset"]
        );
    }
}
