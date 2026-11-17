//! The list's header: the sidebar selection's name and what its scope holds, before the search and the filter
//! narrow it, so the header stays put while typing.

use super::figures::active_cost;
use super::files::Location;
use super::sections::in_group;
use super::{SidebarGroup, SidebarSection};
use crate::cost;
use crate::environment::{EnvItem, Environment};
use crate::scan::ItemType;
use crate::store::ui::SidebarMode;

/// The selected group's label, else the All row's ("All Items", "All Locations").
pub fn title(all: &SidebarGroup, sidebar: &[SidebarSection], group: Option<&str>) -> String {
    group
        .and_then(|key| {
            sidebar
                .iter()
                .flat_map(|section| &section.groups)
                .find(|candidate| candidate.key == key)
        })
        .unwrap_or(all)
        .label
        .clone()
}

/// `9 of 16 load every session · 5.3k tokens`; `3 items` when none of them can cost anything in context.
pub fn item_subtitle(environment: &Environment, mode: SidebarMode, group: Option<&str>) -> String {
    let items: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| in_group(item, mode, group))
        .collect();
    if !items.iter().any(|item| reaches_context(item.item_type)) {
        return counted(items.len(), "item");
    }
    let every_session = items
        .iter()
        .filter(|item| item.loads_every_session())
        .count();
    let tokens: u32 = items.iter().map(|item| active_cost(item).0).sum();
    format!(
        "{every_session} of {} load every session · {} tokens",
        items.len(),
        cost::compact(tokens)
    )
}

/// `268 files` in the selected location, or in all of them.
pub fn file_subtitle(locations: &[Location], group: Option<&str>) -> String {
    let files: usize = locations
        .iter()
        .filter(|location| group.is_none_or(|key| location.key == key))
        .map(|location| location.files.len())
        .sum();
    counted(files, "file")
}

/// Hooks run outside the context and settings files configure it; every other type can cost tokens there.
fn reaches_context(item_type: ItemType) -> bool {
    !matches!(item_type, ItemType::Hook | ItemType::Settings)
}

fn counted(count: usize, thing: &str) -> String {
    format!("{count} {thing}{}", if count == 1 { "" } else { "s" })
}
