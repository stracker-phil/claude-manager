//! The entries of the menus' lists (`menu::lists`) for the open environment: its recent projects, the profiles with
//! the open one checked, its sources and its Files mode locations.

use std::path::Path;

use tauri::{AppHandle, Manager};

use super::lists::{EntryKind, LOCATION, ListEntry, MenuLists, OPEN_RECENT, PROFILE, SOURCE};
use crate::environment::commands::with_scan;
use crate::environment::profiles::ProfileInfo;
use crate::environment::selection::{ProjectInfo, recent_projects};
use crate::environment::switching::{PROFILE_PREFIX, PROJECT_PREFIX};
use crate::list::{ListQuery, SidebarSection, view_for};
use crate::state::AppState;
use crate::store::ui::SidebarMode;

/// Open Recent shows at most this many; the palette's `:` rows list them all.
const RECENT_LIMIT: usize = 12;
const SOURCE_PREFIX: &str = "page:go.source.";
const LOCATION_PREFIX: &str = "page:go.location.";

pub fn recent_entries(projects: &[ProjectInfo], open: Option<&Path>) -> Vec<ListEntry> {
    projects
        .iter()
        .take(RECENT_LIMIT)
        .map(|project| ListEntry {
            command: format!("{PROJECT_PREFIX}{}", project.path.display()),
            label: project.name.clone(),
            kind: EntryKind::Check(open == Some(project.path.as_path())),
            palette_label: None,
        })
        .collect()
}

/// Every profile, the open one checked; the palette offers to switch to each.
pub fn profile_entries(profiles: &[ProfileInfo], open: &Path) -> Vec<ListEntry> {
    profiles
        .iter()
        .map(|profile| ListEntry {
            command: format!("{PROFILE_PREFIX}{}", profile.path.display()),
            label: profile.name.clone(),
            kind: EntryKind::Check(profile.path == open),
            palette_label: Some(format!("Switch to Profile {}", profile.name)),
        })
        .collect()
}

/// The sidebar's groups of Sources mode; the palette goes to a plugin (the groups under a caption) or a source.
pub fn source_entries(sidebar: &[SidebarSection]) -> Vec<ListEntry> {
    group_entries(sidebar, SOURCE_PREFIX, |section| {
        if section.title.is_some() {
            "Go to Plugin"
        } else {
            "Go to Source"
        }
    })
}

pub fn location_entries(sidebar: &[SidebarSection]) -> Vec<ListEntry> {
    group_entries(sidebar, LOCATION_PREFIX, |_| "Go to Location")
}

fn group_entries(
    sidebar: &[SidebarSection],
    prefix: &str,
    verb: impl Fn(&SidebarSection) -> &'static str,
) -> Vec<ListEntry> {
    sidebar
        .iter()
        .flat_map(|section| {
            let verb = verb(section);
            section.groups.iter().map(move |group| ListEntry {
                command: format!("{prefix}{}", group.key),
                label: group.label.clone(),
                kind: EntryKind::Plain,
                palette_label: Some(format!("{verb} {}", group.label)),
            })
        })
        .collect()
}

/// Shows the open environment's lists in the menus with the menus' enabled states (Close Project): Open Recent and
/// Profile at once, Go's lists after the sources were read. Runs as a spawned task, since reading them may scan.
pub fn follow_environment(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        keep_choices(&app);
        super::refresh(&app);
        keep_sources(&app).await;
        super::refresh(&app);
    });
}

/// Go → Source and Location, from the open environment's sidebar; not when another environment opened while this
/// one was scanned (its own `follow_environment` shows its lists).
async fn keep_sources(app: &AppHandle) {
    let groups = with_scan(app.clone(), |paths, environment, scan, selection| {
        let sidebar = |mode| {
            let query = ListQuery {
                mode,
                ..ListQuery::default()
            };
            view_for(paths, selection, &environment, scan, &query).sidebar
        };
        (
            selection.clone(),
            source_entries(&sidebar(SidebarMode::Sources)),
            location_entries(&sidebar(SidebarMode::Files)),
        )
    })
    .await;
    match groups {
        Ok((selection, _, _)) if selection != app.state::<AppState>().environment.selection() => {}
        Ok((_, sources, locations)) => {
            let lists = app.state::<MenuLists>();
            lists.set(&SOURCE, sources);
            lists.set(&LOCATION, locations);
        }
        Err(e) => log::warn!("Couldn't list the sources for the Go menu: {e}"),
    }
}

/// Open Recent and Profile, from what the app keeps.
fn keep_choices(app: &AppHandle) {
    let state = app.state::<AppState>();
    let selection = state.environment.selection();
    let profile = selection.profile(&state.claude);
    let projects = recent_projects(&state.claude, &state.recents.get(), &profile);
    let profiles: Vec<ProfileInfo> = state
        .profiles()
        .iter()
        .map(|profile| ProfileInfo::new(&state.claude, profile))
        .collect();
    let lists = app.state::<MenuLists>();
    lists.set(
        &OPEN_RECENT,
        recent_entries(&projects, selection.project.as_deref()),
    );
    lists.set(&PROFILE, profile_entries(&profiles, &selection.profile));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::list::{Icon, SidebarGroup};

    fn project(name: &str) -> ProjectInfo {
        ProjectInfo {
            path: PathBuf::from("/w/projects").join(name),
            name: name.to_string(),
            display_path: format!("~/projects/{name}"),
        }
    }

    fn profile(folder: &str, name: &str) -> ProfileInfo {
        ProfileInfo {
            path: PathBuf::from("/w/home").join(folder),
            name: name.to_string(),
            display_path: format!("~/{folder}"),
            is_default: folder == ".claude",
        }
    }

    fn group(key: &str, label: &str) -> SidebarGroup {
        SidebarGroup {
            key: key.to_string(),
            label: label.to_string(),
            icon: Icon::default(),
            count: 1,
            count_label: "1".to_string(),
            tooltip: None,
            dimmed: false,
            plugin: None,
            tokens: 0,
        }
    }

    fn section(title: Option<&str>, groups: Vec<SidebarGroup>) -> SidebarSection {
        SidebarSection {
            title: title.map(str::to_string),
            groups,
        }
    }

    fn entry(
        command: &str,
        label: &str,
        kind: EntryKind,
        palette_label: Option<&str>,
    ) -> ListEntry {
        ListEntry {
            command: command.to_string(),
            label: label.to_string(),
            kind,
            palette_label: palette_label.map(str::to_string),
        }
    }

    #[test]
    fn recent_projects_become_check_entries_with_the_open_one_checked() {
        let projects = [project("northwind-shop"), project("acme-notes")];

        let entries = recent_entries(&projects, Some(Path::new("/w/projects/acme-notes")));

        assert_eq!(
            entries,
            [
                entry(
                    "project:select:/w/projects/northwind-shop",
                    "northwind-shop",
                    EntryKind::Check(false),
                    None
                ),
                entry(
                    "project:select:/w/projects/acme-notes",
                    "acme-notes",
                    EntryKind::Check(true),
                    None
                ),
            ]
        );
    }

    #[test]
    fn no_open_project_checks_no_recent_entry() {
        let entries = recent_entries(&[project("acme-notes")], None);
        assert_eq!(entries[0].kind, EntryKind::Check(false));
    }

    #[test]
    fn open_recent_shows_at_most_twelve_projects_in_their_order() {
        let projects: Vec<ProjectInfo> = (1..=15).map(|n| project(&format!("demo-{n}"))).collect();

        let entries = recent_entries(&projects, None);

        let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "demo-1", "demo-2", "demo-3", "demo-4", "demo-5", "demo-6", "demo-7", "demo-8",
                "demo-9", "demo-10", "demo-11", "demo-12"
            ]
        );
    }

    #[test]
    fn no_recent_projects_make_no_entries() {
        assert_eq!(recent_entries(&[], None), Vec::new());
    }

    #[test]
    fn profiles_become_check_entries_with_a_switch_row_for_the_palette() {
        let profiles = [
            profile(".claude", "Default"),
            profile(".claude-work", "Work"),
        ];

        let entries = profile_entries(&profiles, Path::new("/w/home/.claude-work"));

        assert_eq!(
            entries,
            [
                entry(
                    "profile:select:/w/home/.claude",
                    "Default",
                    EntryKind::Check(false),
                    Some("Switch to Profile Default")
                ),
                entry(
                    "profile:select:/w/home/.claude-work",
                    "Work",
                    EntryKind::Check(true),
                    Some("Switch to Profile Work")
                ),
            ]
        );
    }

    #[test]
    fn sources_without_a_caption_are_sources_and_captioned_ones_are_plugins() {
        let sidebar = [
            section(
                None,
                vec![group("user", "User"), group("project", "Project")],
            ),
            section(
                Some("Plugins"),
                vec![group("plugin:review-kit@example-tools", "review-kit")],
            ),
        ];

        assert_eq!(
            source_entries(&sidebar),
            [
                entry(
                    "page:go.source.user",
                    "User",
                    EntryKind::Plain,
                    Some("Go to Source User")
                ),
                entry(
                    "page:go.source.project",
                    "Project",
                    EntryKind::Plain,
                    Some("Go to Source Project")
                ),
                entry(
                    "page:go.source.plugin:review-kit@example-tools",
                    "review-kit",
                    EntryKind::Plain,
                    Some("Go to Plugin review-kit")
                ),
            ]
        );
    }

    #[test]
    fn locations_are_plain_entries_whatever_their_caption() {
        let sidebar = [
            section(None, vec![group("all", "All Locations")]),
            section(Some("Folders"), vec![group("folder:rules", "rules")]),
        ];

        assert_eq!(
            location_entries(&sidebar),
            [
                entry(
                    "page:go.location.all",
                    "All Locations",
                    EntryKind::Plain,
                    Some("Go to Location All Locations")
                ),
                entry(
                    "page:go.location.folder:rules",
                    "rules",
                    EntryKind::Plain,
                    Some("Go to Location rules")
                ),
            ]
        );
    }

    #[test]
    fn an_empty_sidebar_makes_no_source_or_location_entries() {
        assert_eq!(source_entries(&[]), Vec::new());
        assert_eq!(location_entries(&[section(None, Vec::new())]), Vec::new());
    }
}
