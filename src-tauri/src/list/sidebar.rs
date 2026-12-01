//! The sidebar's groups for a mode: sources (plugins under their own caption), the types the environment has, or
//! the locations, below an All Items (All Locations) row that counts them all. A group keeps its place at 0 while
//! the search or the filter hides its rows; a type without items shows only while it is selected.

use super::figures::active_cost;
use super::files::Location;
use super::filter::Filter;
use super::labels::{source_icon, source_note, type_icon, type_note};
use super::rows::{RowContext, path_cost};
use super::{Icon, SidebarGroup, SidebarSection};
use crate::cost;
use crate::environment::{EnvItem, Environment, ItemState};
use crate::scan::{Source, TYPES};
use crate::store::ui::SidebarMode;

const PLUGINS: &str = "Plugins";
const OFF: &str = "off";
/// The All row's key; no source, type or location has it.
pub const ALL_KEY: &str = "all";

/// The All row above `sections`: their counts and costs summed.
pub fn all_group(
    mode: SidebarMode,
    sections: &[SidebarSection],
    sort_by_cost: bool,
) -> SidebarGroup {
    let groups = sections.iter().flat_map(|section| &section.groups);
    let tally = Tally {
        count: groups.clone().map(|group| group.count).sum(),
        cost: groups.map(|group| group.tokens).sum(),
    };
    let label = if mode == SidebarMode::Files {
        "All Locations"
    } else {
        "All Items"
    };
    counted(
        ALL_KEY.into(),
        label.into(),
        Icon::All,
        None,
        tally,
        sort_by_cost,
    )
}

/// Sources or types with the items that match; `selected` is the selected group's key, which keeps an empty type.
pub fn item_groups(
    environment: &Environment,
    mode: SidebarMode,
    filter: &Filter,
    selected: Option<&str>,
    sort_by_cost: bool,
) -> Vec<SidebarSection> {
    let shown: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| filter.item(item))
        .collect();
    let group = |key: String,
                 label: String,
                 icon,
                 tooltip: Option<String>,
                 of: &dyn Fn(&EnvItem) -> bool| {
        let items: Vec<&&EnvItem> = shown.iter().filter(|item| of(item)).collect();
        let tally = Tally {
            count: items.len() as u32,
            cost: items.iter().map(|item| active_cost(item).0).sum(),
        };
        counted(key, label, icon, tooltip, tally, sort_by_cost)
    };
    if mode == SidebarMode::Types {
        let groups = TYPES
            .iter()
            .filter(|info| {
                selected == Some(info.id)
                    || environment
                        .items
                        .iter()
                        .any(|item| item.item_type == info.item_type)
            })
            .map(|info| {
                group(
                    info.id.into(),
                    info.plural.into(),
                    type_icon(info.item_type),
                    Some(type_note(info.item_type).into()),
                    &|item| item.item_type == info.item_type,
                )
            })
            .collect();
        return vec![SidebarSection {
            title: None,
            groups,
        }];
    }
    let (plugins, others): (Vec<Source>, Vec<Source>) = shown_sources(environment)
        .into_iter()
        .partition(|source| matches!(source, Source::Plugin { .. }));
    let groups_of = |sources: Vec<Source>| -> Vec<SidebarGroup> {
        sources
            .iter()
            .map(|source| {
                let shown = group(
                    source.key(),
                    source_label(source, environment),
                    source_icon(source),
                    Some(source_note(source, environment)).filter(|note| !note.is_empty()),
                    &|item| item.source == *source,
                );
                let shown = SidebarGroup {
                    plugin: match source {
                        Source::Plugin { id } => Some(id.clone()),
                        _ => None,
                    },
                    ..shown
                };
                if plugin_is_off(environment, source) {
                    switched_off(shown)
                } else {
                    shown
                }
            })
            .collect()
    };
    sections(groups_of(others), groups_of(plugins))
}

/// Every item of `source` belongs to a plugin that is turned off.
fn plugin_is_off(environment: &Environment, source: &Source) -> bool {
    let mut items = environment
        .items
        .iter()
        .filter(|item| item.source == *source)
        .peekable();
    items.peek().is_some() && items.all(|item| item.state == ItemState::PluginDisabled)
}

/// The sources the sidebar lists: those with items, User always, both project sources while a project is open
/// and Connectors while `claude mcp list` hasn't answered; in source order.
fn shown_sources(environment: &Environment) -> Vec<Source> {
    let mut sources: Vec<Source> = vec![Source::User];
    if environment.project.is_some() {
        sources.extend([Source::Project, Source::ProjectLocal]);
    }
    if environment.connectors_pending {
        sources.push(Source::Connectors);
    }
    for item in &environment.items {
        if !sources.contains(&item.source) {
            sources.push(item.source.clone());
        }
    }
    sources.sort_by_key(source_rank);
    sources
}

/// What the organization and the account bring comes first, then the owner's own sources, from the widest to the
/// narrowest; plugins keep the order they came in.
fn source_rank(source: &Source) -> u8 {
    match source {
        Source::Managed => 0,
        Source::Synced => 1,
        Source::Connectors => 2,
        Source::User => 3,
        Source::Project => 4,
        Source::ProjectLocal => 5,
        Source::Memory => 6,
        Source::Plugin { .. } => 7,
    }
}

/// A source's row title; User names its profile: `User (Default)`.
fn source_label(source: &Source, environment: &Environment) -> String {
    match source {
        Source::User => user_label(environment),
        source => source.label(),
    }
}

fn user_label(environment: &Environment) -> String {
    format!("User ({})", environment.profile.name)
}

/// The locations with the files that match.
pub fn location_groups(
    context: &RowContext,
    locations: &[Location],
    filter: &Filter,
    sort_by_cost: bool,
) -> Vec<SidebarSection> {
    let (plugins, others): (Vec<&Location>, Vec<&Location>) =
        locations.iter().partition(|location| location.is_plugin());
    let groups_of = |locations: Vec<&Location>| -> Vec<SidebarGroup> {
        locations
            .into_iter()
            .map(|location| {
                let files = location.shown_files(context, filter);
                let tally = Tally {
                    count: files.len() as u32,
                    cost: files.iter().map(|path| path_cost(context, path).0).sum(),
                };
                let label = if location.key == Source::User.key() {
                    user_label(context.environment)
                } else {
                    location.label.clone()
                };
                let shown = counted(
                    location.key.clone(),
                    label,
                    location.icon,
                    Some(location.display_root.clone()),
                    tally,
                    sort_by_cost,
                );
                let off = location.is_plugin()
                    && context
                        .environment
                        .items
                        .iter()
                        .find(|item| item.source.key() == location.key)
                        .is_some_and(|item| item.state == ItemState::PluginDisabled);
                if off { switched_off(shown) } else { shown }
            })
            .collect()
    };
    sections(groups_of(others), groups_of(plugins))
}

/// A group's matching rows and their every-session cost.
struct Tally {
    count: u32,
    cost: u32,
}

fn counted(
    key: String,
    label: String,
    icon: Icon,
    tooltip: Option<String>,
    tally: Tally,
    sort_by_cost: bool,
) -> SidebarGroup {
    SidebarGroup {
        key,
        label,
        icon,
        count: tally.count,
        count_label: if sort_by_cost {
            cost::compact(tally.cost)
        } else {
            tally.count.to_string()
        },
        tooltip,
        dimmed: false,
        plugin: None,
        tokens: tally.cost,
    }
}

/// A plugin group none of whose items loads because the plugin is off: dimmed, `off` in its count slot.
fn switched_off(mut group: SidebarGroup) -> SidebarGroup {
    group.dimmed = true;
    group.count_label = OFF.into();
    group.tooltip = Some(match group.tooltip {
        Some(note) => format!("{note} · turned off"),
        None => "Turned off".into(),
    });
    group
}

fn sections(others: Vec<SidebarGroup>, plugins: Vec<SidebarGroup>) -> Vec<SidebarSection> {
    let mut sections = vec![SidebarSection {
        title: None,
        groups: others,
    }];
    if !plugins.is_empty() {
        sections.push(SidebarSection {
            title: Some(PLUGINS.into()),
            groups: plugins,
        });
    }
    sections
}
