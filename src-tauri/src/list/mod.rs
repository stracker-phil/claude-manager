//! The main window's sidebar and item list, built from the open environment for a mode (Sources / Types / Files),
//! a sidebar group, a search and the every-session filter. Pure: `build` takes the resolved environment, its scan
//! and the locations' files (`files::locations` reads them); the page only renders the result (ADR 0001).

pub mod commands;
mod figures;
mod files;
mod filter;
mod group_scope;
mod header;
mod labels;
mod lines;
mod roles;
mod rows;
mod scope;
mod sections;
mod sidebar;
mod states;
pub mod summary;
mod tally;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::claude_paths::ClaudePaths;
use crate::cost::Category;
use crate::edits::ops::Operation;
use crate::environment::Environment;
use crate::environment::selection::Selection;
use crate::scan::{Scan, Source};
use crate::store::ui::SidebarMode;

pub use figures::adds_output;
pub use files::{Location, locations};
pub use labels::{ADDS_OUTPUT, source_icon, type_icon};
pub use roles::{NOT_LOADED, file_role};
pub use rows::{NestedImport, file_id, folder_id, import_row_id, item_places, nested_imports};
pub use scope::{ScopeFact, ScopeSummary};
pub use states::{SHADOWED_BY, import_problem, state_reason};
pub use tally::{GroupTally, group_tallies, group_tally, reaches_context};

/// What the list shows.
#[derive(Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", default)]
pub struct ListQuery {
    pub mode: SidebarMode,
    /// The sidebar group's key (a source key, a type id or a location key); `None` lists everything.
    pub group: Option<String>,
    pub search: String,
    pub every_session_only: bool,
    pub sort_by_cost: bool,
}

/// The sidebar's groups and the list's sections for a query.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ListView {
    /// The list header's title: the sidebar selection's name ("All Items", "Skills", "All Locations").
    pub title: String,
    /// What the selection holds: "9 of 16 load every session · 5.3k tokens", "12 items", "268 files".
    pub subtitle: String,
    /// All Items (All Locations in Files mode): the row above the groups, counting everything they count.
    pub all: SidebarGroup,
    pub sidebar: Vec<SidebarSection>,
    pub sections: Vec<ListSection>,
    /// Set when no row shows: why, and which narrowing to clear.
    pub empty: Option<EmptyList>,
    /// What the detail pane shows for the selected sidebar group while no row is shown: what it is, its items and
    /// their cost, its files; a plugin's facts.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scope: Option<ScopeSummary>,
}

/// A run of sidebar groups, optionally under a caption (Plugins).
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SidebarSection {
    pub title: Option<String>,
    pub groups: Vec<SidebarGroup>,
}

/// A source, type or location in the sidebar; its count follows the search and the filter, 0 included.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SidebarGroup {
    pub key: String,
    pub label: String,
    pub icon: Icon,
    pub count: u32,
    /// What the row shows: the count, or the every-session cost while sorted by cost.
    pub count_label: String,
    pub tooltip: Option<String>,
    /// Nothing in it loads: a plugin that is turned off (its count slot says `off`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub dimmed: bool,
    /// The plugin it lists (Uninstall Plugin…): `name@marketplace`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plugin: Option<String>,
    /// The every-session cost of its matching rows, for the status bar's summary.
    #[serde(skip)]
    #[ts(skip)]
    pub tokens: u32,
}

/// One sticky group header and its rows; sorted by cost the list is one section without a title.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ListSection {
    pub key: String,
    pub title: Option<String>,
    /// The line shared by the rows ("Load every session", a folder's path).
    pub note: Option<String>,
    pub count: u32,
    pub rows: Vec<ListRow>,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    #[default]
    Item,
    /// A file a CLAUDE.md, rule or memory note imports, nested below it.
    Import,
    /// A folder of the file tree; it folds what is below it.
    Folder,
    File,
}

/// When a file's content reaches the context: the Files mode dot.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Load {
    EverySession,
    WhenUsed,
}

/// Which icon a sidebar group or a row shows.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Icon {
    /// All Items and All Locations.
    All,
    Managed,
    Synced,
    User,
    Project,
    ProjectLocal,
    Memory,
    Plugin,
    Connectors,
    ClaudeMd,
    Rule,
    Skill,
    Agent,
    Command,
    Hook,
    McpServer,
    OutputStyle,
    Settings,
    MemoryNote,
    Folder,
    #[default]
    File,
    Import,
}

/// Where a row lives in each mode: the sidebar group that holds it and the row that stands for it, so the
/// selection follows a mode switch.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Places {
    pub sources: Option<String>,
    pub types: Option<String>,
    pub files: Option<String>,
    /// The item's row id in Sources and Types mode.
    pub item: Option<String>,
    /// The file's row id in Files mode.
    pub file: Option<String>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ListRow {
    /// An item id, `file:<path>`, `folder:<path>` or `import:<parent row>:<path>`.
    pub id: String,
    /// The file or folder it stands for; none for a connector.
    pub path: Option<PathBuf>,
    pub kind: RowKind,
    pub icon: Icon,
    pub name: String,
    /// The muted text after the name: the slug (sorted by cost, the source first), a flat file's folder, or what an
    /// import is.
    pub detail: String,
    /// The second line: why it is grayed, then its description, status, keys, load or role (`lines.rs`, `roles.rs`).
    pub description: String,
    /// The second line reads as a warning: a connector that failed to connect.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub warning: bool,
    /// Files mode: whether the file puts tokens into every session or only when used; none for neither.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub load: Option<Load>,
    /// Files mode: New File… can start here (a folder or file of yours, in a folder Claude Code reads).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub new_file: bool,
    /// Remove… is offered: an item (or its file's row) from a source the owner writes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub removable: bool,
    /// The plugin the row's item comes from (Uninstall Plugin…): `name@marketplace`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub plugin: Option<String>,
    /// The item that wins over a shadowed one (Go to Winning Item).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub winner: Option<crate::navigation::RowTarget>,
    /// Nesting below the section (imports, folders).
    pub depth: u32,
    /// The one number: the every-session cost (a folder: its file count); empty for none.
    pub figure: String,
    /// `+1.2k when used`, shown on the selected row only.
    pub when_used: Option<String>,
    /// Shadowed, waiting for approval, not the chosen style, a broken import.
    pub dimmed: bool,
    /// Why it is dimmed, for the command line's reports.
    #[serde(skip)]
    #[ts(skip)]
    pub reason: Option<String>,
    pub tooltip: Option<String>,
    pub places: Places,
    /// The file operations its menus offer, Convert to Skill only for a legacy command; none for folders and
    /// imports.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Operation>>", optional)]
    pub operations: Vec<Operation>,
    /// The cost category the donut highlights; none for folders, files nothing loads, hooks and settings.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub category: Option<Category>,
}

/// Why the list is empty, and which narrowing a button clears.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct EmptyList {
    pub text: String,
    pub clear_search: bool,
    pub clear_every_session: bool,
}

/// The sidebar and the list for `query`, with the selected group's summary; Files mode reads the locations' folders
/// first.
pub fn view_for(
    paths: &ClaudePaths,
    selection: &Selection,
    environment: &Environment,
    scan: &Scan,
    query: &ListQuery,
) -> ListView {
    let found = if query.mode == SidebarMode::Files {
        locations(paths, selection, scan)
    } else {
        Vec::new()
    };
    ListView {
        scope: group_scope::group_summary(
            environment,
            scan,
            query.mode,
            query.group.as_deref(),
            paths.home(),
        ),
        ..build(environment, scan, &found, query)
    }
}

/// The sidebar and the list for `query`; `locations` matter only in Files mode.
pub fn build(
    environment: &Environment,
    scan: &Scan,
    locations: &[Location],
    query: &ListQuery,
) -> ListView {
    let filter = filter::Filter::new(query);
    let context = rows::RowContext::new(environment, scan);
    let (sidebar, sections) = match query.mode {
        SidebarMode::Files => (
            sidebar::location_groups(&context, locations, &filter, query.sort_by_cost),
            sections::file_sections(&context, locations, &filter, query),
        ),
        mode => (
            sidebar::item_groups(
                environment,
                mode,
                &filter,
                query.group.as_deref(),
                query.sort_by_cost,
            ),
            sections::item_sections(&context, &filter, query),
        ),
    };
    let all = sidebar::all_group(query.mode, &sidebar, query.sort_by_cost);
    let title = header::title(&all, &sidebar, query.group.as_deref());
    let subtitle = match query.mode {
        SidebarMode::Files => header::file_subtitle(locations, query.group.as_deref()),
        mode => header::item_subtitle(environment, mode, query.group.as_deref()),
    };
    let empty = sections
        .iter()
        .all(|section| section.rows.is_empty())
        .then(|| empty_list(environment, query));
    ListView {
        title,
        subtitle,
        all,
        sidebar,
        sections: sections
            .into_iter()
            .filter(|section| !section.rows.is_empty())
            .collect(),
        empty,
        scope: None,
    }
}

fn empty_list(environment: &Environment, query: &ListQuery) -> EmptyList {
    let things = if query.mode == SidebarMode::Files {
        "files"
    } else {
        "items"
    };
    let search = query.search.trim();
    let awaits_connectors = environment.connectors_pending
        && query.mode == SidebarMode::Sources
        && query.group.as_deref() == Some(Source::Connectors.key().as_str());
    let text = if !search.is_empty() {
        format!("No {things} match “{search}”.")
    } else if awaits_connectors {
        labels::CONNECTORS_PENDING.into()
    } else if query.every_session_only {
        "Nothing here loads into every session.".into()
    } else {
        format!("No {things} here.")
    };
    EmptyList {
        text,
        clear_search: !search.is_empty(),
        clear_every_session: query.every_session_only,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{self, Cost};
    use crate::environment::profiles::tildify;
    use crate::environment::{EnvItem, ItemState, ProfileInfo, ProjectInfo};
    use crate::scan::{Import, ImportState, Item, ItemType, Source};

    const HOME: &str = "/w/home";
    const PROJECT: &str = "/w/home/projects/app";
    const DRAFT: &str = "Draft release notes from merged changes";

    const CLAUDE_MD: &str = "user/claude-md/CLAUDE.md";
    const COMMIT_RULE: &str = "user/rule/commit-messages";
    const USER_SKILL: &str = "user/skill/release-notes";
    const STYLE: &str = "user/output-style/concise";
    const PROJECT_SKILL: &str = "project/skill/release-notes";
    const SERVER: &str = "project/mcp-server/acme-db";
    const LOCAL_SETTINGS: &str = "project-local/settings/settings.local.json";
    const AGENT: &str = "plugin:review-kit@example-tools/agent/review-kit:security-auditor";

    type Spec = (Item, Cost, ItemState, Option<&'static str>);

    fn item(source: Source, item_type: ItemType, slug: &str, name: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), name.into())
    }

    fn at(item: Item, path: &str) -> Item {
        Item {
            path: Some(PathBuf::from(path)),
            ..item
        }
    }

    fn described(item: Item, description: &str) -> Item {
        Item {
            description: description.into(),
            ..item
        }
    }

    fn plugin() -> Source {
        Source::Plugin {
            id: "review-kit@example-tools".into(),
        }
    }

    fn spec(item: Item, every_session: u32, when_used: u32, state: ItemState) -> Spec {
        (
            item,
            Cost {
                every_session,
                when_used,
            },
            state,
            None,
        )
    }

    fn shadowed(mut spec: Spec, by: &'static str) -> Spec {
        spec.3 = Some(by);
        spec
    }

    fn import(reference: &str, state: ImportState, text: &str, imports: Vec<Import>) -> Import {
        Import {
            reference: reference.into(),
            path: PathBuf::from(format!("/w/home/.claude/{reference}")),
            state,
            text: text.into(),
            imports,
        }
    }

    fn environment(project: bool, specs: Vec<Spec>) -> (Environment, Scan) {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let items: Vec<EnvItem> = specs
            .iter()
            .map(|(item, cost, state, by)| {
                EnvItem::new(item, *cost, *state, (*by).map(String::from))
            })
            .collect();
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: project.then(|| ProjectInfo::new(&paths, Path::new(PROJECT))),
            items,
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &crate::cost::Budget::from(0)),
        };
        let scan = Scan {
            items: specs.into_iter().map(|spec| spec.0).collect(),
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        };
        (environment, scan)
    }

    /// Eight items over User, Project, Project (Only You) and a plugin, one of each way of not loading.
    fn sample() -> (Environment, Scan) {
        let claude_md = Item {
            imports: vec![
                import(
                    "docs/glossary.md",
                    ImportState::Loaded,
                    &"x".repeat(36),
                    vec![
                        import("docs/missing.md", ImportState::Missing, "", vec![]),
                        import("docs/deep.md", ImportState::TooDeep, "", vec![]),
                    ],
                ),
                import("docs/locked.md", ImportState::Unreadable, "", vec![]),
            ],
            ..at(
                item(Source::User, ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md"),
                "/w/home/.claude/CLAUDE.md",
            )
        };
        environment(
            true,
            vec![
                spec(claude_md, 200, 0, ItemState::Active),
                spec(
                    item(
                        Source::User,
                        ItemType::Rule,
                        "commit-messages",
                        "Commit messages",
                    ),
                    120,
                    0,
                    ItemState::Active,
                ),
                shadowed(
                    spec(
                        described(
                            item(
                                Source::User,
                                ItemType::Skill,
                                "release-notes",
                                "Release notes",
                            ),
                            DRAFT,
                        ),
                        30,
                        900,
                        ItemState::Shadowed,
                    ),
                    PROJECT_SKILL,
                ),
                spec(
                    item(Source::User, ItemType::OutputStyle, "concise", "Concise"),
                    15,
                    0,
                    ItemState::InactiveStyle,
                ),
                spec(
                    described(
                        item(
                            Source::Project,
                            ItemType::Skill,
                            "release-notes",
                            "Release notes",
                        ),
                        DRAFT,
                    ),
                    30,
                    1200,
                    ItemState::Active,
                ),
                spec(
                    item(Source::Project, ItemType::McpServer, "acme-db", "acme-db"),
                    80,
                    0,
                    ItemState::NeedsApproval,
                ),
                spec(
                    item(
                        Source::ProjectLocal,
                        ItemType::Settings,
                        "settings.local.json",
                        "settings.local.json",
                    ),
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(
                        plugin(),
                        ItemType::Agent,
                        "review-kit:security-auditor",
                        "Security auditor",
                    ),
                    25,
                    600,
                    ItemState::Active,
                ),
            ],
        )
    }

    fn query(mode: SidebarMode) -> ListQuery {
        ListQuery {
            mode,
            ..ListQuery::default()
        }
    }

    fn view(query: &ListQuery) -> ListView {
        let (environment, scan) = sample();
        build(&environment, &scan, &[], query)
    }

    fn searching(mode: SidebarMode, search: &str) -> ListQuery {
        ListQuery {
            search: search.into(),
            ..query(mode)
        }
    }

    fn every_session(mode: SidebarMode) -> ListQuery {
        ListQuery {
            every_session_only: true,
            ..query(mode)
        }
    }

    fn by_cost(mode: SidebarMode) -> ListQuery {
        ListQuery {
            sort_by_cost: true,
            ..query(mode)
        }
    }

    fn grouped(mode: SidebarMode, group: &str) -> ListQuery {
        ListQuery {
            group: Some(group.into()),
            ..query(mode)
        }
    }

    fn row<'a>(view: &'a ListView, id: &str) -> &'a ListRow {
        view.sections
            .iter()
            .flat_map(|section| &section.rows)
            .find(|row| row.id == id)
            .unwrap_or_else(|| panic!("no row `{id}`"))
    }

    fn item_ids(view: &ListView) -> Vec<&str> {
        view.sections
            .iter()
            .flat_map(|section| &section.rows)
            .filter(|row| row.kind == RowKind::Item)
            .map(|row| row.id.as_str())
            .collect()
    }

    fn row_ids(section: &ListSection) -> Vec<String> {
        section.rows.iter().map(|row| row.id.clone()).collect()
    }

    fn outline(section: &ListSection) -> Vec<(&str, u32, RowKind)> {
        section
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row.depth, row.kind))
            .collect()
    }

    fn counts(view: &ListView) -> Vec<(&str, u32)> {
        view.sidebar
            .iter()
            .flat_map(|section| &section.groups)
            .map(|group| (group.key.as_str(), group.count))
            .collect()
    }

    fn count_labels(view: &ListView) -> Vec<&str> {
        view.sidebar
            .iter()
            .flat_map(|section| &section.groups)
            .map(|group| group.count_label.as_str())
            .collect()
    }

    #[test]
    fn sources_mode_lists_a_section_per_source_with_what_the_source_is() {
        let view = view(&query(SidebarMode::Sources));

        let sections: Vec<(&str, Option<&str>, Option<&str>, u32)> = view
            .sections
            .iter()
            .map(|section| {
                (
                    section.key.as_str(),
                    section.title.as_deref(),
                    section.note.as_deref(),
                    section.count,
                )
            })
            .collect();
        assert_eq!(
            sections,
            [
                ("user", Some("User"), None, 4),
                ("project", Some("Project"), None, 2),
                (
                    "project-local",
                    Some("Project (Only You)"),
                    Some("Only you · not shared"),
                    1
                ),
                (
                    "plugin:review-kit@example-tools",
                    Some("review-kit"),
                    Some("Plugin · read-only"),
                    1
                ),
            ]
        );
        assert_eq!(view.empty, None);
    }

    #[test]
    fn a_source_group_lists_its_items_by_type_in_type_order_and_leaves_empty_types_out() {
        let view = view(&grouped(SidebarMode::Sources, "user"));

        let sections: Vec<(&str, Option<&str>, Option<&str>, u32)> = view
            .sections
            .iter()
            .map(|section| {
                (
                    section.key.as_str(),
                    section.title.as_deref(),
                    section.note.as_deref(),
                    section.count,
                )
            })
            .collect();
        assert_eq!(
            sections,
            [
                ("claude-md", Some("Context Files"), None, 1),
                ("rule", Some("Rules"), None, 1),
                ("skill", Some("Skills"), None, 1),
                ("output-style", Some("Output Styles"), None, 1),
            ]
        );
        assert_eq!(item_ids(&view), [CLAUDE_MD, COMMIT_RULE, USER_SKILL, STYLE]);
    }

    #[test]
    fn types_mode_lists_a_section_per_type_and_a_type_group_lists_its_items_by_source() {
        let all = view(&query(SidebarMode::Types));
        let skills = view(&grouped(SidebarMode::Types, "skill"));

        let types: Vec<&str> = all.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(
            types,
            [
                "claude-md",
                "rule",
                "skill",
                "agent",
                "mcp-server",
                "output-style",
                "settings"
            ]
        );
        let sources: Vec<(&str, Option<&str>, Option<&str>)> = skills
            .sections
            .iter()
            .map(|s| (s.key.as_str(), s.title.as_deref(), s.note.as_deref()))
            .collect();
        assert_eq!(
            sources,
            [
                ("user", Some("User"), None),
                ("project", Some("Project"), None),
            ]
        );
        assert_eq!(item_ids(&skills), [USER_SKILL, PROJECT_SKILL]);
    }

    #[test]
    fn a_project_group_in_sources_mode_lists_its_types() {
        let view = view(&grouped(SidebarMode::Sources, "project"));

        let types: Vec<&str> = view.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(types, ["skill", "mcp-server"]);
        assert_eq!(item_ids(&view), [PROJECT_SKILL, SERVER]);
    }

    #[test]
    fn imports_nest_below_their_claude_md_up_to_two_levels() {
        let view = view(&query(SidebarMode::Sources));

        let glossary = format!("import:{CLAUDE_MD}:/w/home/.claude/docs/glossary.md");
        assert_eq!(
            row_ids(&view.sections[0]),
            [
                CLAUDE_MD.to_string(),
                glossary.clone(),
                format!("import:{glossary}:/w/home/.claude/docs/missing.md"),
                format!("import:{glossary}:/w/home/.claude/docs/deep.md"),
                format!("import:{CLAUDE_MD}:/w/home/.claude/docs/locked.md"),
                COMMIT_RULE.to_string(),
                USER_SKILL.to_string(),
                STYLE.to_string(),
            ]
        );
    }

    #[test]
    fn a_broken_import_is_dimmed_with_its_reason_and_a_good_one_shows_its_cost() {
        let view = view(&query(SidebarMode::Sources));

        let imports: Vec<(u32, &str, &str, &str, bool)> = view.sections[0]
            .rows
            .iter()
            .filter(|row| row.kind == RowKind::Import)
            .map(|row| {
                (
                    row.depth,
                    row.name.as_str(),
                    row.detail.as_str(),
                    row.figure.as_str(),
                    row.dimmed,
                )
            })
            .collect();
        assert_eq!(
            imports,
            [
                (1, "docs/glossary.md", "glossary.md", "10", false),
                (2, "docs/missing.md", "Missing", "", true),
                (
                    2,
                    "docs/deep.md",
                    "Not loaded: Claude Code follows imports only 4 deep",
                    "",
                    true
                ),
                (1, "docs/locked.md", "Can't read it", "", true),
            ]
        );
    }

    #[test]
    fn an_import_row_belongs_to_the_group_of_its_item_and_stands_for_its_file() {
        let view = view(&query(SidebarMode::Sources));

        let glossary = row(
            &view,
            &format!("import:{CLAUDE_MD}:/w/home/.claude/docs/glossary.md"),
        );
        assert_eq!(glossary.icon, Icon::Import);
        assert_eq!(
            glossary.places,
            Places {
                sources: Some("user".into()),
                types: Some("claude-md".into()),
                files: Some("user".into()),
                item: None,
                file: Some("file:/w/home/.claude/docs/glossary.md".into()),
            }
        );
        let missing = row(
            &view,
            &format!(
                "import:import:{CLAUDE_MD}:/w/home/.claude/docs/glossary.md:/w/home/.claude/docs/missing.md"
            ),
        );
        assert_eq!(
            missing.tooltip.as_deref(),
            Some("/w/home/.claude/docs/missing.md\nMissing")
        );
    }

    #[test]
    fn only_claude_md_files_rules_and_memory_notes_nest_their_imports() {
        let imports = vec![import("docs/a.md", ImportState::Loaded, "text", vec![])];
        let with_imports = |source: Source, item_type: ItemType, slug: &str| Item {
            imports: imports.clone(),
            ..item(source, item_type, slug, slug)
        };
        let (environment, scan) = environment(
            true,
            vec![
                spec(
                    with_imports(Source::User, ItemType::Rule, "r"),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    with_imports(Source::User, ItemType::Skill, "s"),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    with_imports(Source::User, ItemType::Agent, "a"),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    with_imports(Source::Memory, ItemType::MemoryNote, "m"),
                    1,
                    0,
                    ItemState::Active,
                ),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Types));

        let nested: Vec<&str> = view
            .sections
            .iter()
            .filter(|section| section.rows.iter().any(|row| row.kind == RowKind::Import))
            .map(|section| section.key.as_str())
            .collect();
        assert_eq!(nested, ["memory", "rule"]);
    }

    #[test]
    fn an_item_row_says_why_it_is_grayed_and_what_it_costs() {
        let view = view(&query(SidebarMode::Sources));

        type Shown<'a> = (&'a str, &'a str, &'a str, bool, &'a str, Option<&'a str>);
        let rows: Vec<Shown> = [
            CLAUDE_MD,
            COMMIT_RULE,
            USER_SKILL,
            STYLE,
            PROJECT_SKILL,
            SERVER,
            LOCAL_SETTINGS,
            AGENT,
        ]
        .into_iter()
        .map(|id| {
            let row = row(&view, id);
            (
                id,
                row.detail.as_str(),
                row.description.as_str(),
                row.dimmed,
                row.figure.as_str(),
                row.when_used.as_deref(),
            )
        })
        .collect();
        let expected: [Shown; 8] = [
            (CLAUDE_MD, "", "Loads every session", false, "200", None),
            (
                COMMIT_RULE,
                "commit-messages",
                "Loads every session",
                false,
                "120",
                None,
            ),
            (
                USER_SKILL,
                "release-notes",
                "Shadowed by Release notes (Project) · Draft release notes from merged changes",
                true,
                "30",
                Some("+900 when used"),
            ),
            (
                STYLE,
                "",
                "Not the chosen output style · Loads every session while it is the chosen style",
                true,
                "15",
                None,
            ),
            (
                PROJECT_SKILL,
                "release-notes",
                DRAFT,
                false,
                "30",
                Some("+1.2k when used"),
            ),
            (
                SERVER,
                "",
                "Waiting for approval in Claude Code · Its tools load every session",
                true,
                "80",
                None,
            ),
            (
                LOCAL_SETTINGS,
                "",
                "Not loaded into context",
                false,
                "",
                None,
            ),
            (
                AGENT,
                "review-kit:security-auditor",
                "Its description loads every session; it runs in its own context",
                false,
                "25",
                Some("+600 in its own context"),
            ),
        ];
        assert_eq!(rows, expected);
    }

    #[test]
    fn a_shadowed_item_without_a_known_winner_is_just_shadowed() {
        let (environment, scan) = environment(
            false,
            vec![shadowed(
                spec(
                    item(Source::User, ItemType::Skill, "lost", "Lost"),
                    1,
                    0,
                    ItemState::Shadowed,
                ),
                "project/skill/gone",
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        let row = row(&view, "user/skill/lost");
        assert_eq!(
            row.description,
            "Shadowed · Its description loads every session, the rest when used"
        );
        assert!(row.dimmed);
    }

    #[test]
    fn a_shadowed_item_row_links_to_its_winner_and_other_rows_do_not() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(
            row(&view, USER_SKILL).winner,
            Some(crate::navigation::RowTarget {
                id: PROJECT_SKILL.into(),
                places: Places {
                    sources: Some("project".into()),
                    types: Some("skill".into()),
                    files: Some("project".into()),
                    item: Some(PROJECT_SKILL.into()),
                    file: None,
                },
                every_session: true,
            })
        );
        for id in [PROJECT_SKILL, COMMIT_RULE, STYLE, SERVER] {
            assert_eq!(row(&view, id).winner, None, "{id}");
        }
    }

    #[test]
    fn the_file_row_of_a_shadowed_item_links_to_the_winner_but_a_file_of_several_items_does_not() {
        let user_file = "/w/home/.claude/skills/release-notes/SKILL.md";
        let shared_file = "/w/home/.claude/shared.md";
        let loser = |path| {
            shadowed(
                spec(
                    at(
                        item(
                            Source::User,
                            ItemType::Skill,
                            "release-notes",
                            "Release notes",
                        ),
                        path,
                    ),
                    30,
                    900,
                    ItemState::Shadowed,
                ),
                PROJECT_SKILL,
            )
        };
        let other = at(
            item(Source::User, ItemType::Rule, "other", "Other"),
            shared_file,
        );
        let (environment, scan) = environment(
            true,
            vec![
                loser(user_file),
                spec(
                    item(
                        Source::Project,
                        ItemType::Skill,
                        "release-notes",
                        "Release notes",
                    ),
                    30,
                    1200,
                    ItemState::Active,
                ),
                shadowed(
                    spec(
                        at(
                            item(Source::User, ItemType::Skill, "twin", "Twin"),
                            shared_file,
                        ),
                        1,
                        0,
                        ItemState::Shadowed,
                    ),
                    PROJECT_SKILL,
                ),
                spec(other, 1, 0, ItemState::Active),
            ],
        );
        let place = place_in(
            "user",
            "User",
            Icon::User,
            "/w/home/.claude",
            &[user_file, shared_file],
        );

        let view = build(&environment, &scan, &[place], &query(SidebarMode::Files));

        assert_eq!(
            row(&view, &format!("file:{user_file}"))
                .winner
                .as_ref()
                .map(|winner| winner.id.as_str()),
            Some(PROJECT_SKILL)
        );
        assert_eq!(row(&view, &format!("file:{shared_file}")).winner, None);
    }

    #[test]
    fn an_agents_file_row_says_its_prompt_costs_in_its_own_context() {
        let agent_file = "/w/home/.claude/agents/auditor.md";
        let (environment, scan) = environment(
            true,
            vec![spec(
                at(
                    item(Source::User, ItemType::Agent, "auditor", "Auditor"),
                    agent_file,
                ),
                25,
                600,
                ItemState::Active,
            )],
        );
        let place = place_in("user", "User", Icon::User, "/w/home/.claude", &[agent_file]);

        let view = build(&environment, &scan, &[place], &query(SidebarMode::Files));

        assert_eq!(
            row(&view, &format!("file:{agent_file}"))
                .when_used
                .as_deref(),
            Some("+600 in its own context")
        );
    }

    #[test]
    fn a_slug_that_only_repeats_the_name_in_any_case_is_not_shown() {
        let (environment, scan) = environment(
            false,
            vec![spec(
                item(Source::User, ItemType::Hook, "Stop", "stop"),
                1,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(row(&view, "user/hook/Stop").detail, "");
    }

    #[test]
    fn the_tooltip_joins_the_description_and_the_reason() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(
            row(&view, USER_SKILL).tooltip.as_deref(),
            Some("Draft release notes from merged changes\nShadowed by Release notes (Project)")
        );
        assert_eq!(row(&view, PROJECT_SKILL).tooltip.as_deref(), Some(DRAFT));
        assert_eq!(row(&view, COMMIT_RULE).tooltip, None);
    }

    #[test]
    fn a_row_carries_where_it_lives_in_every_mode() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(
            row(&view, CLAUDE_MD).places,
            Places {
                sources: Some("user".into()),
                types: Some("claude-md".into()),
                files: Some("user".into()),
                item: Some(CLAUDE_MD.into()),
                file: Some("file:/w/home/.claude/CLAUDE.md".into()),
            }
        );
        assert_eq!(
            row(&view, AGENT).places,
            Places {
                sources: Some("plugin:review-kit@example-tools".into()),
                types: Some("agent".into()),
                files: Some("plugin:review-kit@example-tools".into()),
                item: Some(AGENT.into()),
                file: None,
            }
        );
    }

    #[test]
    fn a_connector_has_no_place_in_files_mode() {
        let (environment, scan) = environment(
            false,
            vec![spec(
                item(Source::Connectors, ItemType::McpServer, "notion", "notion"),
                10,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            row(&view, "connectors/mcp-server/notion").places,
            Places {
                sources: Some("connectors".into()),
                types: Some("mcp-server".into()),
                files: None,
                item: Some("connectors/mcp-server/notion".into()),
                file: None,
            }
        );
    }

    #[test]
    fn an_item_row_and_its_imports_carry_the_file_they_stand_for() {
        let view = view(&query(SidebarMode::Sources));

        let paths: Vec<(RowKind, Option<&Path>)> = [
            CLAUDE_MD.to_string(),
            format!("import:{CLAUDE_MD}:/w/home/.claude/docs/glossary.md"),
            format!("import:{CLAUDE_MD}:/w/home/.claude/docs/locked.md"),
        ]
        .iter()
        .map(|id| {
            let found = row(&view, id);
            (found.kind, found.path.as_deref())
        })
        .collect();
        assert_eq!(
            paths,
            [
                (RowKind::Item, Some(Path::new("/w/home/.claude/CLAUDE.md"))),
                (
                    RowKind::Import,
                    Some(Path::new("/w/home/.claude/docs/glossary.md"))
                ),
                (
                    RowKind::Import,
                    Some(Path::new("/w/home/.claude/docs/locked.md"))
                ),
            ]
        );
    }

    #[test]
    fn files_and_folders_carry_their_absolute_path() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        for (id, path) in [
            ("folder:/w/home/.claude/rules", "/w/home/.claude/rules"),
            (
                "folder:/w/home/.claude/skills/release-notes",
                "/w/home/.claude/skills/release-notes",
            ),
            (
                "file:/w/home/.claude/notes.txt",
                "/w/home/.claude/notes.txt",
            ),
            (
                "file:/w/home/.claude/settings.json",
                "/w/home/.claude/settings.json",
            ),
            ("file:/w/home/shared/CLAUDE.md", "/w/home/shared/CLAUDE.md"),
        ] {
            assert_eq!(
                row(&view, id).path.as_deref(),
                Some(Path::new(path)),
                "{id}"
            );
        }
    }

    #[test]
    fn a_connector_row_has_no_path() {
        let (environment, scan) = environment(
            false,
            vec![spec(
                item(Source::Connectors, ItemType::McpServer, "notion", "notion"),
                10,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(row(&view, "connectors/mcp-server/notion").path, None);
    }

    #[test]
    fn a_row_serializes_its_path_as_a_string() {
        let (environment, scan) = sample();
        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        let json = serde_json::to_value(row(&view, CLAUDE_MD)).unwrap();

        assert_eq!(json["path"], "/w/home/.claude/CLAUDE.md");
    }

    #[test]
    fn item_rows_offer_duplicate_move_and_rename_and_only_a_command_offers_convert() {
        let (environment, scan) = environment(
            false,
            vec![
                spec(
                    at(
                        item(Source::User, ItemType::Command, "standup", "Standup"),
                        "/w/home/.claude/commands/standup.md",
                    ),
                    5,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(
                        Source::User,
                        ItemType::Skill,
                        "release-notes",
                        "Release notes",
                    ),
                    5,
                    0,
                    ItemState::Active,
                ),
            ],
        );
        let basics = vec![
            crate::edits::ops::Operation::Duplicate,
            crate::edits::ops::Operation::Move,
            crate::edits::ops::Operation::Rename,
        ];

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            row(&view, "user/command/standup").operations,
            [basics.clone(), vec![crate::edits::ops::Operation::Convert]].concat()
        );
        assert_eq!(row(&view, "user/skill/release-notes").operations, basics);
    }

    #[test]
    fn import_and_folder_rows_offer_no_file_operations() {
        let sources = view(&query(SidebarMode::Sources));
        let files = files_view(&[user_place()], &query(SidebarMode::Files));

        let imports: Vec<&ListRow> = sources
            .sections
            .iter()
            .flat_map(|section| &section.rows)
            .filter(|row| row.kind == RowKind::Import)
            .collect();
        assert!(!imports.is_empty());
        assert!(imports.iter().all(|row| row.operations.is_empty()));
        let folder = row(&files, "folder:/w/home/.claude/rules");
        assert_eq!(folder.kind, RowKind::Folder);
        assert!(folder.operations.is_empty());
    }

    #[test]
    fn item_rows_are_removable_unless_the_app_never_writes_their_source() {
        let (environment, scan) = environment(
            true,
            vec![
                spec(
                    item(
                        Source::User,
                        ItemType::Rule,
                        "commit-messages",
                        "Commit messages",
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(Source::Project, ItemType::McpServer, "acme-db", "acme-db"),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(
                        plugin(),
                        ItemType::Agent,
                        "review-kit:security-auditor",
                        "Security auditor",
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(
                        Source::Managed,
                        ItemType::ClaudeMd,
                        "CLAUDE.md",
                        "CLAUDE.md",
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        for (id, removable) in [
            (COMMIT_RULE, true),
            (SERVER, true),
            (AGENT, false),
            ("managed/claude-md/CLAUDE.md", false),
        ] {
            assert_eq!(row(&view, id).removable, removable, "{id}");
        }
    }

    #[test]
    fn a_file_row_is_removable_when_its_own_item_is() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        for (path, removable) in [
            ("/w/home/.claude/CLAUDE.md", true),
            ("/w/home/.claude/rules/commit-messages.md", true),
            ("/w/home/.claude/settings.json", true),
            ("/w/home/.claude/skills/release-notes/SKILL.md", true),
            ("/w/home/.claude/notes.txt", false),
            (
                "/w/home/.claude/skills/release-notes/scripts/collect.sh",
                false,
            ),
        ] {
            assert_eq!(
                row(&view, &format!("file:{path}")).removable,
                removable,
                "{path}"
            );
        }
    }

    #[test]
    fn a_file_row_of_a_read_only_item_or_of_several_items_is_not_removable() {
        let agent_file = "/w/home/.claude/plugins/review-kit/agents/a.md";
        let shared_file = "/w/home/.claude/shared.md";
        let (environment, scan) = environment(
            true,
            vec![
                spec(
                    at(
                        item(
                            plugin(),
                            ItemType::Agent,
                            "review-kit:security-auditor",
                            "Security auditor",
                        ),
                        agent_file,
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at(
                        item(Source::User, ItemType::Rule, "one", "One"),
                        shared_file,
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at(
                        item(Source::User, ItemType::Skill, "two", "Two"),
                        shared_file,
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
            ],
        );
        let place = place_in(
            "user",
            "User",
            Icon::User,
            "/w/home/.claude",
            &[agent_file, shared_file],
        );

        let view = build(&environment, &scan, &[place], &query(SidebarMode::Files));

        for path in [agent_file, shared_file] {
            assert!(!row(&view, &format!("file:{path}")).removable, "{path}");
        }
    }

    #[test]
    fn a_search_needs_every_word_in_any_case_across_name_slug_description_and_source() {
        for (search, expected) in [
            ("release", vec![USER_SKILL, PROJECT_SKILL]),
            ("RELEASE project", vec![PROJECT_SKILL]),
            ("merged  CHANGES", vec![USER_SKILL, PROJECT_SKILL]),
            ("only you", vec![LOCAL_SETTINGS]),
            ("review-kit", vec![AGENT]),
            ("security auditor", vec![AGENT]),
            ("acme-db", vec![SERVER]),
            (
                "   ",
                vec![
                    CLAUDE_MD,
                    COMMIT_RULE,
                    USER_SKILL,
                    STYLE,
                    PROJECT_SKILL,
                    SERVER,
                    LOCAL_SETTINGS,
                    AGENT,
                ],
            ),
        ] {
            let view = view(&searching(SidebarMode::Sources, search));

            assert_eq!(item_ids(&view), expected, "{search:?}");
        }
    }

    #[test]
    fn the_every_session_filter_keeps_only_active_items_that_cost_every_session() {
        let view = view(&every_session(SidebarMode::Sources));

        assert_eq!(
            item_ids(&view),
            [CLAUDE_MD, COMMIT_RULE, PROJECT_SKILL, AGENT]
        );
    }

    #[test]
    fn sidebar_counts_follow_the_search_and_the_filter_and_stay_at_zero() {
        let all = view(&query(SidebarMode::Sources));
        let release = view(&searching(SidebarMode::Sources, "release"));
        let every = view(&every_session(SidebarMode::Sources));
        let nothing = view(&searching(SidebarMode::Sources, "zzz"));

        let keys = [
            "user",
            "project",
            "project-local",
            "plugin:review-kit@example-tools",
        ];
        let expect =
            |counts: [u32; 4]| -> Vec<(&str, u32)> { keys.iter().copied().zip(counts).collect() };
        assert_eq!(counts(&all), expect([4, 2, 1, 1]));
        assert_eq!(counts(&release), expect([1, 1, 0, 0]));
        assert_eq!(counts(&every), expect([2, 1, 0, 1]));
        assert_eq!(counts(&nothing), expect([0, 0, 0, 0]));
    }

    #[test]
    fn the_sources_sidebar_puts_plugins_under_their_own_caption() {
        let view = view(&query(SidebarMode::Sources));

        let sections: Vec<(Option<&str>, Vec<(&str, &str, Icon, Option<&str>)>)> = view
            .sidebar
            .iter()
            .map(|section| {
                (
                    section.title.as_deref(),
                    section
                        .groups
                        .iter()
                        .map(|group| {
                            (
                                group.key.as_str(),
                                group.label.as_str(),
                                group.icon,
                                group.tooltip.as_deref(),
                            )
                        })
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            sections,
            [
                (
                    None,
                    vec![
                        ("user", "User (Default)", Icon::User, Some("~/.claude")),
                        ("project", "Project", Icon::Project, Some("~/projects/app")),
                        (
                            "project-local",
                            "Project (Only You)",
                            Icon::ProjectLocal,
                            Some("Only you · not shared")
                        ),
                    ]
                ),
                (
                    Some("Plugins"),
                    vec![(
                        "plugin:review-kit@example-tools",
                        "review-kit",
                        Icon::Plugin,
                        Some("Plugin · read-only")
                    )]
                ),
            ]
        );
    }

    #[test]
    fn the_plugins_caption_is_left_out_without_plugins() {
        let (environment, scan) = environment(
            false,
            vec![spec(
                item(Source::User, ItemType::Rule, "r", "R"),
                1,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(view.sidebar.len(), 1);
        assert_eq!(view.sidebar[0].title, None);
    }

    fn lint_helpers() -> Source {
        Source::Plugin {
            id: "lint-helpers@example-tools".into(),
        }
    }

    const REVIEW_AGENT_FILE: &str = "/w/home/.claude/plugins/review-kit/agents/a.md";
    const LINT_AGENT_FILE: &str = "/w/home/Developer/lint-helpers/agents/b.md";

    fn one_plugin_off_environment() -> (Environment, Scan) {
        environment(
            false,
            vec![
                spec(
                    at(
                        item(plugin(), ItemType::Agent, "review-kit:a", "A"),
                        REVIEW_AGENT_FILE,
                    ),
                    25,
                    600,
                    ItemState::PluginDisabled,
                ),
                spec(
                    at(
                        item(lint_helpers(), ItemType::Agent, "lint-helpers:b", "B"),
                        LINT_AGENT_FILE,
                    ),
                    25,
                    600,
                    ItemState::Active,
                ),
            ],
        )
    }

    fn plugin_groups(view: &ListView) -> Vec<(&str, bool, &str, Option<&str>)> {
        view.sidebar
            .iter()
            .filter(|section| section.title.as_deref() == Some("Plugins"))
            .flat_map(|section| &section.groups)
            .map(|group| {
                (
                    group.key.as_str(),
                    group.dimmed,
                    group.count_label.as_str(),
                    group.tooltip.as_deref(),
                )
            })
            .collect()
    }

    #[test]
    fn a_plugin_group_with_all_items_off_is_dimmed_with_off_in_the_sources_sidebar() {
        let (environment, scan) = one_plugin_off_environment();

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            plugin_groups(&view),
            [
                (
                    "plugin:review-kit@example-tools",
                    true,
                    "off",
                    Some("Plugin · read-only · turned off")
                ),
                (
                    "plugin:lint-helpers@example-tools",
                    false,
                    "1",
                    Some("Plugin · read-only")
                ),
            ]
        );
    }

    #[test]
    fn a_plugin_group_with_all_items_off_is_dimmed_with_off_in_the_files_sidebar() {
        let (environment, scan) = one_plugin_off_environment();
        let places = [
            place_in(
                "plugin:review-kit@example-tools",
                "review-kit",
                Icon::Plugin,
                "/w/home/.claude/plugins/review-kit",
                &[REVIEW_AGENT_FILE],
            ),
            place_in(
                "plugin:lint-helpers@example-tools",
                "lint-helpers",
                Icon::Plugin,
                "/w/home/Developer/lint-helpers",
                &[LINT_AGENT_FILE],
            ),
        ];

        let view = build(&environment, &scan, &places, &query(SidebarMode::Files));

        assert_eq!(
            plugin_groups(&view),
            [
                (
                    "plugin:review-kit@example-tools",
                    true,
                    "off",
                    Some("~/.claude/plugins/review-kit · turned off")
                ),
                (
                    "plugin:lint-helpers@example-tools",
                    false,
                    "1",
                    Some("~/Developer/lint-helpers")
                ),
            ]
        );
    }

    #[test]
    fn a_plugin_group_with_one_item_that_still_loads_is_not_dimmed() {
        let (environment, scan) = environment(
            false,
            vec![
                spec(
                    item(plugin(), ItemType::Agent, "review-kit:a", "A"),
                    25,
                    600,
                    ItemState::PluginDisabled,
                ),
                spec(
                    item(plugin(), ItemType::Agent, "review-kit:b", "B"),
                    25,
                    600,
                    ItemState::Active,
                ),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            plugin_groups(&view),
            [(
                "plugin:review-kit@example-tools",
                false,
                "2",
                Some("Plugin · read-only")
            )]
        );
    }

    #[test]
    fn rows_of_items_that_are_off_show_no_figure_and_no_when_used() {
        for state in [
            ItemState::Unavailable,
            ItemState::Disabled,
            ItemState::PluginDisabled,
        ] {
            let (environment, scan) = environment(
                false,
                vec![spec(
                    item(
                        Source::User,
                        ItemType::Skill,
                        "release-notes",
                        "Release notes",
                    ),
                    30,
                    900,
                    state,
                )],
            );

            let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

            let shown = row(&view, USER_SKILL);
            assert_eq!(shown.figure, "", "{state:?}");
            assert_eq!(shown.when_used, None, "{state:?}");
            assert!(shown.dimmed, "{state:?}");
        }
    }

    fn hook_row(event: &str, description: &str, cost: u32, state: ItemState) -> ListRow {
        let (environment, scan) = environment(
            false,
            vec![spec(
                described(
                    item(Source::User, ItemType::Hook, event, event),
                    description,
                ),
                cost,
                0,
                state,
            )],
        );
        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        row(&view, &format!("user/hook/{event}")).clone()
    }

    #[test]
    fn an_active_hook_on_a_context_event_shows_varies_and_says_it_adds_its_output() {
        for event in [
            "SessionStart",
            "UserPromptSubmit",
            "PostToolUse",
            "SubagentStart",
        ] {
            let shown = hook_row(event, "say hello", 0, ItemState::Active);

            assert_eq!(shown.figure, "varies", "{event}");
            assert_eq!(
                shown.tooltip.as_deref(),
                Some("say hello\nAdds its output to the context"),
                "{event}"
            );
        }
    }

    #[test]
    fn a_hook_on_another_event_and_an_inactive_context_hook_show_nothing_special() {
        let stop = hook_row("Stop", "say done", 0, ItemState::Active);
        let off = hook_row("PostToolUse", "say hello", 0, ItemState::PluginDisabled);

        assert_eq!(stop.figure, "");
        assert_eq!(stop.tooltip.as_deref(), Some("say done"));
        assert_eq!(off.figure, "");
        assert_eq!(off.tooltip.as_deref(), Some("say hello\nNot loaded"));
    }

    #[test]
    fn a_hook_without_a_description_says_on_which_event_it_runs_and_whether_it_adds_context() {
        let adds = hook_row("SessionStart", "", 0, ItemState::Active);
        let quiet = hook_row("Stop", "", 0, ItemState::Active);

        assert_eq!(
            adds.description,
            "Runs on SessionStart; adds its output to the context"
        );
        assert_eq!(quiet.description, "Runs on Stop; not loaded into context");
    }

    #[test]
    fn the_hook_type_note_says_some_hooks_add_their_output_to_the_context() {
        let (environment, scan) = environment(
            false,
            vec![spec(
                item(Source::User, ItemType::Hook, "Stop", "Stop"),
                0,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Types));

        let hooks = view
            .sidebar
            .iter()
            .flat_map(|section| &section.groups)
            .find(|group| group.key == "hook")
            .unwrap();
        assert_eq!(
            hooks.tooltip.as_deref(),
            Some("Run on events; some add their output to the context")
        );
    }

    #[test]
    fn the_sidebar_always_lists_user_and_adds_both_project_sources_while_a_project_is_open() {
        let rule = || {
            vec![spec(
                item(Source::User, ItemType::Rule, "r", "R"),
                1,
                0,
                ItemState::Active,
            )]
        };
        let (closed, closed_scan) = environment(false, rule());
        let (open, open_scan) = environment(true, rule());
        let (empty, empty_scan) = environment(false, vec![]);
        let sources = query(SidebarMode::Sources);

        assert_eq!(
            counts(&build(&closed, &closed_scan, &[], &sources)),
            [("user", 1)]
        );
        assert_eq!(
            counts(&build(&open, &open_scan, &[], &sources)),
            [("user", 1), ("project", 0), ("project-local", 0)]
        );
        assert_eq!(
            counts(&build(&empty, &empty_scan, &[], &sources)),
            [("user", 0)]
        );
    }

    fn connectors_group_tooltip(view: &ListView) -> Option<(u32, Option<String>)> {
        view.sidebar
            .iter()
            .flat_map(|section| &section.groups)
            .find(|group| group.key == "connectors")
            .map(|group| (group.count, group.tooltip.clone()))
    }

    #[test]
    fn while_the_connectors_are_pending_the_sources_sidebar_lists_them_empty_with_a_checking_note()
    {
        let (mut environment, scan) = sample();
        environment.connectors_pending = true;

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            connectors_group_tooltip(&view),
            Some((0, Some("Checking MCP servers…".into())))
        );
    }

    #[test]
    fn the_connectors_group_is_left_out_of_the_sidebar_before_it_has_items_and_is_not_pending() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(connectors_group_tooltip(&view), None);
    }

    #[test]
    fn once_listed_the_connectors_note_names_the_command() {
        let (mut environment, scan) = sample();
        environment.items.push(EnvItem::new(
            &item(
                Source::Connectors,
                ItemType::McpServer,
                "calendar",
                "calendar",
            ),
            Cost::default(),
            ItemState::Active,
            None,
        ));

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            connectors_group_tooltip(&view),
            Some((1, Some("From claude mcp list".into())))
        );
    }

    #[test]
    fn the_pending_connectors_group_explains_its_empty_list() {
        let (mut environment, scan) = sample();
        environment.connectors_pending = true;

        let view = build(
            &environment,
            &scan,
            &[],
            &grouped(SidebarMode::Sources, "connectors"),
        );

        assert!(view.sections.is_empty());
        assert_eq!(
            view.empty,
            Some(EmptyList {
                text: "Checking MCP servers…".into(),
                clear_search: false,
                clear_every_session: false,
            })
        );
    }

    #[test]
    fn a_pending_connectors_group_does_not_change_the_empty_text_of_other_groups() {
        let (mut environment, scan) = sample();
        environment.connectors_pending = true;

        let view = build(
            &environment,
            &scan,
            &[],
            &searching(SidebarMode::Sources, "zzz"),
        );

        assert_eq!(
            view.empty.map(|empty| empty.text),
            Some("No items match “zzz”.".to_string())
        );
    }

    #[test]
    fn the_types_sidebar_lists_every_type_with_its_count() {
        let view = view(&query(SidebarMode::Types));

        assert_eq!(view.sidebar.len(), 1);
        assert_eq!(view.sidebar[0].title, None);
        assert_eq!(
            counts(&view),
            [
                ("claude-md", 1),
                ("rule", 1),
                ("skill", 2),
                ("agent", 1),
                ("mcp-server", 1),
                ("output-style", 1),
                ("settings", 1),
            ]
        );
        let labels: Vec<&str> = view.sidebar[0]
            .groups
            .iter()
            .map(|group| group.label.as_str())
            .collect();
        assert_eq!(
            labels,
            [
                "Context Files",
                "Rules",
                "Skills",
                "Agents",
                "MCP Servers",
                "Output Styles",
                "Settings Files",
            ]
        );
        assert_eq!(view.sidebar[0].groups[0].icon, Icon::ClaudeMd);
        assert_eq!(
            view.sidebar[0].groups[0].tooltip.as_deref(),
            Some("Load every session")
        );
    }

    fn type_keys(view: &ListView) -> Vec<&str> {
        counts(view).into_iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn the_types_sidebar_leaves_out_types_the_environment_has_no_items_of() {
        let view = view(&query(SidebarMode::Types));

        let keys = type_keys(&view);

        for absent in ["memory", "command", "hook"] {
            assert!(!keys.contains(&absent), "{absent}");
        }
    }

    #[test]
    fn a_type_stays_in_the_types_sidebar_at_zero_while_the_search_or_the_filter_empties_it() {
        let nothing = view(&searching(SidebarMode::Types, "zzz"));
        let every = view(&every_session(SidebarMode::Types));

        assert_eq!(
            counts(&nothing),
            [
                ("claude-md", 0),
                ("rule", 0),
                ("skill", 0),
                ("agent", 0),
                ("mcp-server", 0),
                ("output-style", 0),
                ("settings", 0),
            ]
        );
        assert_eq!(
            counts(&every),
            [
                ("claude-md", 1),
                ("rule", 1),
                ("skill", 1),
                ("agent", 1),
                ("mcp-server", 0),
                ("output-style", 0),
                ("settings", 0),
            ]
        );
    }

    #[test]
    fn a_selected_type_without_items_is_listed_in_its_place_at_zero() {
        let view = view(&grouped(SidebarMode::Types, "command"));

        assert_eq!(
            counts(&view),
            [
                ("claude-md", 1),
                ("rule", 1),
                ("skill", 2),
                ("agent", 1),
                ("command", 0),
                ("mcp-server", 1),
                ("output-style", 1),
                ("settings", 1),
            ]
        );
    }

    #[test]
    fn memory_is_listed_second_in_the_types_sidebar_once_there_are_notes() {
        let (environment, scan) = environment(
            false,
            vec![
                spec(
                    item(Source::User, ItemType::Rule, "r", "R"),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(Source::Memory, ItemType::MemoryNote, "m", "M"),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(Source::User, ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md"),
                    1,
                    0,
                    ItemState::Active,
                ),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Types));

        assert_eq!(type_keys(&view), ["claude-md", "memory", "rule"]);
        assert_eq!(view.sidebar[0].groups[1].label, "Memory");
    }

    #[test]
    fn the_sources_sidebar_lists_sources_in_the_prototypes_order_with_plugins_last() {
        let on = |source: Source| {
            spec(
                item(source, ItemType::Rule, "r", "R"),
                1,
                0,
                ItemState::Active,
            )
        };
        let (environment, scan) = environment(
            false,
            vec![
                on(Source::Memory),
                on(plugin()),
                on(Source::User),
                on(Source::Managed),
                on(Source::Connectors),
                on(Source::Synced),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        let sections: Vec<Vec<&str>> = view
            .sidebar
            .iter()
            .map(|section| section.groups.iter().map(|g| g.key.as_str()).collect())
            .collect();
        assert_eq!(
            sections,
            [
                vec!["managed", "synced", "connectors", "user", "memory"],
                vec!["plugin:review-kit@example-tools"],
            ]
        );
    }

    #[test]
    fn the_project_sources_sit_between_user_and_memory() {
        let (environment, scan) = environment(
            true,
            vec![spec(
                item(Source::Memory, ItemType::MemoryNote, "m", "M"),
                1,
                0,
                ItemState::Active,
            )],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(
            type_keys(&view),
            ["user", "project", "project-local", "memory"]
        );
    }

    #[test]
    fn the_user_row_names_the_profile() {
        let (mut environment, scan) = sample();
        environment.profile.name = "Work".into();

        let sources = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(sources.sidebar[0].groups[0].label, "User (Work)");
    }

    #[test]
    fn the_files_sidebar_names_the_profile_on_the_user_location_only() {
        let (mut environment, scan) = files_environment();
        environment.profile.name = "Work".into();

        let view = build(
            &environment,
            &scan,
            &[user_place(), project_place()],
            &query(SidebarMode::Files),
        );

        let labels: Vec<&str> = view.sidebar[0]
            .groups
            .iter()
            .map(|group| group.label.as_str())
            .collect();
        assert_eq!(labels, ["User (Work)", "Project"]);
    }

    #[test]
    fn the_list_sections_keep_the_plain_source_titles() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(view.sections[0].title.as_deref(), Some("User"));
    }

    #[test]
    fn the_all_row_sums_every_group_and_says_all_items() {
        let view = view(&query(SidebarMode::Sources));

        assert_eq!(
            view.all,
            SidebarGroup {
                key: "all".into(),
                label: "All Items".into(),
                icon: Icon::All,
                count: 8,
                count_label: "8".into(),
                tooltip: None,
                dimmed: false,
                plugin: None,
                tokens: 375,
            }
        );
    }

    #[test]
    fn the_all_row_counts_the_same_in_types_mode() {
        let view = view(&query(SidebarMode::Types));

        assert_eq!((view.all.label.as_str(), view.all.count), ("All Items", 8));
    }

    #[test]
    fn the_all_row_shows_the_every_session_cost_while_sorted_by_cost() {
        for mode in [SidebarMode::Sources, SidebarMode::Types] {
            let view = view(&by_cost(mode));

            assert_eq!(view.all.count_label, "375", "{mode:?}");
            assert_eq!(view.all.count, 8, "{mode:?}");
        }
    }

    #[test]
    fn the_all_row_follows_the_search_and_the_filter() {
        let release = view(&searching(SidebarMode::Sources, "release"));
        let every = view(&every_session(SidebarMode::Types));
        let nothing = view(&searching(SidebarMode::Sources, "zzz"));

        assert_eq!(
            [release.all.count, every.all.count, nothing.all.count],
            [2, 4, 0]
        );
    }

    #[test]
    fn the_all_row_in_files_mode_says_all_locations_and_sums_the_files() {
        let places = [user_place(), project_place()];

        let counted = files_view(&places, &query(SidebarMode::Files));
        let costed = files_view(&places, &by_cost(SidebarMode::Files));

        assert_eq!(
            (
                counted.all.label.as_str(),
                counted.all.key.as_str(),
                counted.all.icon,
                counted.all.count,
                counted.all.count_label.as_str()
            ),
            ("All Locations", "all", Icon::All, 10, "10")
        );
        assert_eq!(costed.all.count_label, "330");
    }

    #[test]
    fn the_all_row_is_listed_even_when_nothing_is_found() {
        let (environment, scan) = environment(false, vec![]);

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!((view.all.label.as_str(), view.all.count), ("All Items", 0));
    }

    #[test]
    fn sidebar_counts_show_the_every_session_cost_while_sorted_by_cost() {
        let counted = view(&query(SidebarMode::Sources));
        let costed = view(&by_cost(SidebarMode::Sources));

        assert_eq!(count_labels(&counted), ["4", "2", "1", "1"]);
        assert_eq!(count_labels(&costed), ["320", "30", "0", "25"]);
        assert_eq!(counts(&costed), counts(&counted));
    }

    #[test]
    fn sorted_by_cost_the_list_is_one_section_without_a_title_most_expensive_first() {
        let view = view(&by_cost(SidebarMode::Sources));

        assert_eq!(view.sections.len(), 1);
        let section = &view.sections[0];
        assert_eq!(section.key, "cost");
        assert_eq!(section.title, None);
        assert_eq!(section.note, None);
        assert_eq!(section.count, 8);
        let rows: Vec<(&str, &str)> = section
            .rows
            .iter()
            .map(|row| (row.id.as_str(), row.detail.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (CLAUDE_MD, "User"),
                (COMMIT_RULE, "User · commit-messages"),
                (PROJECT_SKILL, "Project · release-notes"),
                (AGENT, "review-kit · review-kit:security-auditor"),
                (SERVER, "Project"),
                (STYLE, "User"),
                (USER_SKILL, "User · release-notes"),
                (LOCAL_SETTINGS, "Project (Only You)"),
            ]
        );
        assert!(section.rows.iter().all(|row| row.kind == RowKind::Item));
    }

    #[test]
    fn sorted_by_cost_equal_costs_are_ordered_by_name_ignoring_case() {
        let named = |slug: &str, name: &str| {
            spec(
                item(Source::User, ItemType::Rule, slug, name),
                5,
                0,
                ItemState::Active,
            )
        };
        let (environment, scan) = environment(
            false,
            vec![named("g", "Gamma"), named("b", "beta"), named("a", "Alpha")],
        );

        let view = build(&environment, &scan, &[], &by_cost(SidebarMode::Sources));

        assert_eq!(
            item_ids(&view),
            ["user/rule/a", "user/rule/b", "user/rule/g"]
        );
    }

    #[test]
    fn sorted_by_cost_still_follows_the_group_the_search_and_the_filter() {
        let in_project = view(&ListQuery {
            sort_by_cost: true,
            ..grouped(SidebarMode::Sources, "project")
        });
        let loading = view(&ListQuery {
            sort_by_cost: true,
            ..every_session(SidebarMode::Types)
        });

        assert_eq!(item_ids(&in_project), [PROJECT_SKILL, SERVER]);
        assert_eq!(
            item_ids(&loading),
            [CLAUDE_MD, COMMIT_RULE, PROJECT_SKILL, AGENT]
        );
    }

    #[test]
    fn nothing_found_says_why_and_which_narrowing_to_clear() {
        let (environment, scan) = environment(false, vec![]);
        let with = |query: ListQuery| build(&environment, &scan, &[], &query).empty;

        for (query, text, clear_search, clear_every_session) in [
            (query(SidebarMode::Sources), "No items here.", false, false),
            (query(SidebarMode::Types), "No items here.", false, false),
            (query(SidebarMode::Files), "No files here.", false, false),
            (
                searching(SidebarMode::Sources, "  nothing "),
                "No items match “nothing”.",
                true,
                false,
            ),
            (
                searching(SidebarMode::Files, "nothing"),
                "No files match “nothing”.",
                true,
                false,
            ),
            (
                every_session(SidebarMode::Sources),
                "Nothing here loads into every session.",
                false,
                true,
            ),
            (
                ListQuery {
                    every_session_only: true,
                    ..searching(SidebarMode::Sources, "nothing")
                },
                "No items match “nothing”.",
                true,
                true,
            ),
        ] {
            assert_eq!(
                with(query.clone()),
                Some(EmptyList {
                    text: text.into(),
                    clear_search,
                    clear_every_session,
                }),
                "{query:?}"
            );
        }
    }

    #[test]
    fn a_search_without_a_match_empties_the_list_and_keeps_the_sidebar() {
        let view = view(&searching(SidebarMode::Sources, "zzz"));

        assert!(view.sections.is_empty());
        assert_eq!(
            view.empty,
            Some(EmptyList {
                text: "No items match “zzz”.".into(),
                clear_search: true,
                clear_every_session: false,
            })
        );
        assert_eq!(view.sidebar[0].groups.len(), 3);
    }

    #[test]
    fn a_list_view_serializes_with_the_names_the_page_reads() {
        let view = view(&query(SidebarMode::Sources));

        let json = serde_json::to_value(&view).unwrap();

        assert_eq!(json["empty"], serde_json::Value::Null);
        assert_eq!(
            json["all"],
            json!({
                "key": "all",
                "label": "All Items",
                "icon": "all",
                "count": 8,
                "countLabel": "8",
                "tooltip": null,
            })
        );
        assert_eq!(json["sidebar"][1]["title"], "Plugins");
        assert_eq!(
            json["sidebar"][0]["groups"][0],
            json!({
                "key": "user",
                "label": "User (Default)",
                "icon": "user",
                "count": 4,
                "countLabel": "4",
                "tooltip": "~/.claude",
            })
        );
        assert_eq!(json["sections"][1]["key"], "project");
        assert_eq!(json["sections"][1]["count"], 2);
        assert_eq!(
            json["sections"][1]["rows"][0],
            json!({
                "id": PROJECT_SKILL,
                "path": null,
                "kind": "item",
                "icon": "skill",
                "name": "Release notes",
                "detail": "release-notes",
                "description": DRAFT,
                "depth": 0,
                "figure": "30",
                "whenUsed": "+1.2k when used",
                "dimmed": false,
                "tooltip": DRAFT,
                "places": {
                    "sources": "project",
                    "types": "skill",
                    "files": "project",
                    "item": PROJECT_SKILL,
                    "file": null,
                },
                "operations": ["duplicate", "move", "rename"],
                "removable": true,
                "category": "skills",
            })
        );
    }

    #[test]
    fn nested_imports_are_listed_depth_first_with_their_row_ids_and_depths() {
        let imports = vec![
            import(
                "a.md",
                ImportState::Loaded,
                "x",
                vec![import(
                    "b.md",
                    ImportState::Loaded,
                    "x",
                    vec![import("c.md", ImportState::Missing, "", vec![])],
                )],
            ),
            import("d.md", ImportState::Unreadable, "", vec![]),
        ];

        let found = nested_imports("item", &imports);

        let row_a = "import:item:/w/home/.claude/a.md".to_string();
        let row_b = format!("import:{row_a}:/w/home/.claude/b.md");
        let row_c = format!("import:{row_b}:/w/home/.claude/c.md");
        assert_eq!(
            found
                .iter()
                .map(|nested| (
                    nested.row_id.clone(),
                    nested.depth,
                    nested.import.reference.as_str()
                ))
                .collect::<Vec<_>>(),
            [
                (row_a, 0, "a.md"),
                (row_b, 1, "b.md"),
                (row_c, 2, "c.md"),
                ("import:item:/w/home/.claude/d.md".to_string(), 0, "d.md"),
            ]
        );
    }

    #[test]
    fn an_import_row_id_names_the_row_it_hangs_below_and_its_file() {
        assert_eq!(
            import_row_id(CLAUDE_MD, Path::new("/w/home/.claude/docs/a.md")),
            "import:user/claude-md/CLAUDE.md:/w/home/.claude/docs/a.md"
        );
    }

    #[test]
    fn a_row_without_a_category_leaves_the_field_out_of_the_json() {
        let view = view(&query(SidebarMode::Sources));

        let json = serde_json::to_value(row(&view, LOCAL_SETTINGS)).unwrap();

        assert!(json.as_object().unwrap().get("category").is_none());
    }

    #[test]
    fn item_rows_carry_the_cost_category_of_their_type() {
        let view = view(&query(SidebarMode::Sources));

        let categories: Vec<(&str, Option<Category>)> = [
            CLAUDE_MD,
            COMMIT_RULE,
            USER_SKILL,
            STYLE,
            PROJECT_SKILL,
            SERVER,
            LOCAL_SETTINGS,
            AGENT,
        ]
        .into_iter()
        .map(|id| (id, row(&view, id).category))
        .collect();
        assert_eq!(
            categories,
            [
                (CLAUDE_MD, Some(Category::ContextFiles)),
                (COMMIT_RULE, Some(Category::ContextFiles)),
                (USER_SKILL, Some(Category::Skills)),
                (STYLE, Some(Category::OutputStyle)),
                (PROJECT_SKILL, Some(Category::Skills)),
                (SERVER, Some(Category::Mcp)),
                (LOCAL_SETTINGS, None),
                (AGENT, Some(Category::Agents)),
            ]
        );
    }

    #[test]
    fn import_rows_take_the_category_of_the_item_they_hang_below() {
        let view = view(&query(SidebarMode::Sources));

        let imports: Vec<Option<Category>> = view.sections[0]
            .rows
            .iter()
            .filter(|row| row.kind == RowKind::Import)
            .map(|row| row.category)
            .collect();

        assert_eq!(imports, [Some(Category::ContextFiles); 4]);
    }

    #[test]
    fn file_rows_take_the_category_of_their_first_item_and_unlisted_files_and_folders_have_none() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        for (id, expected) in [
            (
                "file:/w/home/.claude/CLAUDE.md",
                Some(Category::ContextFiles),
            ),
            (
                "file:/w/home/.claude/rules/commit-messages.md",
                Some(Category::ContextFiles),
            ),
            (
                "file:/w/home/.claude/skills/release-notes/SKILL.md",
                Some(Category::Skills),
            ),
            ("file:/w/home/.claude/settings.json", None),
            ("file:/w/home/.claude/notes.txt", None),
            ("folder:/w/home/.claude/rules", None),
        ] {
            assert_eq!(row(&view, id).category, expected, "{id}");
        }
    }

    #[test]
    fn an_empty_list_serializes_with_camel_case_flags() {
        let empty = EmptyList {
            text: "No items here.".into(),
            clear_search: true,
            clear_every_session: false,
        };

        assert_eq!(
            serde_json::to_value(&empty).unwrap(),
            json!({
                "text": "No items here.",
                "clearSearch": true,
                "clearEverySession": false,
            })
        );
    }

    #[test]
    fn icons_and_row_kinds_serialize_in_camel_case() {
        for (icon, expected) in [
            (Icon::ClaudeMd, "claudeMd"),
            (Icon::McpServer, "mcpServer"),
            (Icon::OutputStyle, "outputStyle"),
            (Icon::ProjectLocal, "projectLocal"),
            (Icon::MemoryNote, "memoryNote"),
            (Icon::Import, "import"),
        ] {
            assert_eq!(serde_json::to_value(icon).unwrap(), expected);
        }
        for (kind, expected) in [
            (RowKind::Item, "item"),
            (RowKind::Import, "import"),
            (RowKind::Folder, "folder"),
            (RowKind::File, "file"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), expected);
        }
    }

    #[test]
    fn a_query_reads_camel_case_and_defaults_what_is_missing() {
        let full: ListQuery = serde_json::from_value(json!({
            "mode": "files",
            "group": "user",
            "search": "rules",
            "everySessionOnly": true,
            "sortByCost": true,
        }))
        .unwrap();
        let empty: ListQuery = serde_json::from_value(json!({})).unwrap();

        assert_eq!(
            full,
            ListQuery {
                mode: SidebarMode::Files,
                group: Some("user".into()),
                search: "rules".into(),
                every_session_only: true,
                sort_by_cost: true,
            }
        );
        assert_eq!(empty, query(SidebarMode::Sources));
    }

    fn place_in(key: &str, label: &str, icon: Icon, root: &str, files: &[&str]) -> Location {
        let mut files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        files.sort();
        files.dedup();
        Location {
            key: key.into(),
            label: label.into(),
            icon,
            root: PathBuf::from(root),
            display_root: tildify(Path::new(HOME), Path::new(root)),
            files,
            home: PathBuf::from(HOME),
            sizes: Default::default(),
        }
    }

    fn user_place() -> Location {
        place_in(
            "user",
            "User",
            Icon::User,
            "/w/home/.claude",
            &[
                "/w/home/.claude/CLAUDE.md",
                "/w/home/.claude/notes.txt",
                "/w/home/.claude/settings.json",
                "/w/home/.claude/rules/commit-messages.md",
                "/w/home/.claude/rules/Zeta.md",
                "/w/home/.claude/rules/alpha.md",
                "/w/home/.claude/skills/release-notes/SKILL.md",
                "/w/home/.claude/skills/release-notes/scripts/collect.sh",
                "/w/home/shared/CLAUDE.md",
            ],
        )
    }

    fn project_place() -> Location {
        place_in(
            "project",
            "Project",
            Icon::Project,
            PROJECT,
            &["/w/home/projects/app/CLAUDE.md"],
        )
    }

    fn files_environment() -> (Environment, Scan) {
        let at_user = |item_type: ItemType, slug: &str, name: &str, path: &str| {
            at(item(Source::User, item_type, slug, name), path)
        };
        environment(
            true,
            vec![
                spec(
                    at_user(
                        ItemType::ClaudeMd,
                        "CLAUDE.md",
                        "CLAUDE.md",
                        "/w/home/.claude/CLAUDE.md",
                    ),
                    200,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at_user(
                        ItemType::Rule,
                        "commit-messages",
                        "Commit messages",
                        "/w/home/.claude/rules/commit-messages.md",
                    ),
                    120,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at_user(
                        ItemType::Settings,
                        "settings.json",
                        "settings.json",
                        "/w/home/.claude/settings.json",
                    ),
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at_user(
                        ItemType::Hook,
                        "Stop",
                        "Stop",
                        "/w/home/.claude/settings.json",
                    ),
                    10,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at_user(
                        ItemType::Skill,
                        "release-notes",
                        "Release notes",
                        "/w/home/.claude/skills/release-notes/SKILL.md",
                    ),
                    30,
                    900,
                    ItemState::Shadowed,
                ),
            ],
        )
    }

    fn files_view(places: &[Location], query: &ListQuery) -> ListView {
        let (environment, scan) = files_environment();
        build(&environment, &scan, places, query)
    }

    #[test]
    fn files_mode_lists_folders_before_files_each_ignoring_case_with_outside_files_first() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        assert_eq!(view.sections.len(), 1);
        let section = &view.sections[0];
        assert_eq!(
            (
                section.key.as_str(),
                section.title.as_deref(),
                section.note.as_deref(),
                section.count
            ),
            ("user", Some("User"), Some("~/.claude"), 9)
        );
        assert_eq!(
            outline(section),
            [
                ("~/shared/CLAUDE.md", 0, RowKind::File),
                ("rules", 0, RowKind::Folder),
                ("alpha.md", 1, RowKind::File),
                ("commit-messages.md", 1, RowKind::File),
                ("Zeta.md", 1, RowKind::File),
                ("skills", 0, RowKind::Folder),
                ("release-notes", 1, RowKind::Folder),
                ("scripts", 2, RowKind::Folder),
                ("collect.sh", 3, RowKind::File),
                ("SKILL.md", 2, RowKind::File),
                ("CLAUDE.md", 0, RowKind::File),
                ("notes.txt", 0, RowKind::File),
                ("settings.json", 0, RowKind::File),
            ]
        );
    }

    #[test]
    fn a_folder_row_shows_how_many_files_are_below_it() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let folders: Vec<(&str, &str, &str)> = view.sections[0]
            .rows
            .iter()
            .filter(|row| row.kind == RowKind::Folder)
            .map(|row| (row.id.as_str(), row.name.as_str(), row.figure.as_str()))
            .collect();
        assert_eq!(
            folders,
            [
                ("folder:/w/home/.claude/rules", "rules", "3"),
                ("folder:/w/home/.claude/skills", "skills", "2"),
                (
                    "folder:/w/home/.claude/skills/release-notes",
                    "release-notes",
                    "2"
                ),
                (
                    "folder:/w/home/.claude/skills/release-notes/scripts",
                    "scripts",
                    "1"
                ),
            ]
        );
    }

    #[test]
    fn a_file_no_item_stands_for_says_nothing_loads_it() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let notes = row(&view, "file:/w/home/.claude/notes.txt");
        assert_eq!(notes.kind, RowKind::File);
        assert_eq!(notes.icon, Icon::File);
        assert_eq!(notes.detail, "");
        assert_eq!(notes.description, super::NOT_LOADED);
        assert_eq!(notes.load, None);
        assert_eq!(notes.tooltip.as_deref(), Some(super::NOT_LOADED));
        assert_eq!(notes.figure, "");
        assert!(!notes.dimmed);
        assert_eq!(
            notes.places,
            Places {
                sources: Some("user".into()),
                types: None,
                files: Some("user".into()),
                item: None,
                file: Some("file:/w/home/.claude/notes.txt".into()),
            }
        );
    }

    #[test]
    fn a_file_with_items_shows_their_types_and_the_cost_of_those_that_load() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let claude_md = row(&view, "file:/w/home/.claude/CLAUDE.md");
        assert_eq!(
            (
                claude_md.icon,
                claude_md.detail.as_str(),
                claude_md.description.as_str(),
                claude_md.load,
                claude_md.figure.as_str(),
                claude_md.dimmed
            ),
            (
                Icon::ClaudeMd,
                "",
                "Context file · Every session",
                Some(Load::EverySession),
                "200",
                false
            )
        );
        assert_eq!(
            claude_md.places,
            Places {
                sources: Some("user".into()),
                types: Some("claude-md".into()),
                files: Some("user".into()),
                item: Some(CLAUDE_MD.into()),
                file: Some("file:/w/home/.claude/CLAUDE.md".into()),
            }
        );
        let settings = row(&view, "file:/w/home/.claude/settings.json");
        assert_eq!(
            (
                settings.icon,
                settings.detail.as_str(),
                settings.description.as_str(),
                settings.load,
                settings.figure.as_str(),
                settings.dimmed
            ),
            (
                Icon::Settings,
                "",
                "Settings file, Hook · Every session",
                Some(Load::EverySession),
                "10",
                false
            )
        );
    }

    #[test]
    fn a_file_whose_items_all_fail_to_load_is_dimmed_with_the_reason_and_costs_nothing() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let skill = row(&view, "file:/w/home/.claude/skills/release-notes/SKILL.md");

        assert!(skill.dimmed);
        assert_eq!(skill.detail, "");
        assert_eq!(skill.description, "Shadowed");
        assert_eq!(skill.load, None);
        assert_eq!(skill.figure, "");
        assert_eq!(skill.when_used, None);
        assert_eq!(skill.tooltip.as_deref(), Some("Shadowed"));
    }

    #[test]
    fn the_files_sidebar_lists_locations_with_their_file_counts_and_plugins_under_a_caption() {
        let plugin_place = place_in(
            "plugin:review-kit@example-tools",
            "review-kit",
            Icon::Plugin,
            "/w/home/.claude/plugins/review-kit",
            &["/w/home/.claude/plugins/review-kit/agents/a.md"],
        );

        let view = files_view(
            &[user_place(), project_place(), plugin_place],
            &query(SidebarMode::Files),
        );

        let sections: Vec<(Option<&str>, Vec<(&str, &str, Icon, u32, Option<&str>)>)> = view
            .sidebar
            .iter()
            .map(|section| {
                (
                    section.title.as_deref(),
                    section
                        .groups
                        .iter()
                        .map(|g| {
                            (
                                g.key.as_str(),
                                g.label.as_str(),
                                g.icon,
                                g.count,
                                g.tooltip.as_deref(),
                            )
                        })
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            sections,
            [
                (
                    None,
                    vec![
                        ("user", "User (Default)", Icon::User, 9, Some("~/.claude")),
                        (
                            "project",
                            "Project",
                            Icon::Project,
                            1,
                            Some("~/projects/app")
                        ),
                    ]
                ),
                (
                    Some("Plugins"),
                    vec![(
                        "plugin:review-kit@example-tools",
                        "review-kit",
                        Icon::Plugin,
                        1,
                        Some("~/.claude/plugins/review-kit")
                    )]
                ),
            ]
        );
    }

    #[test]
    fn a_location_group_keeps_that_location_and_the_sidebar_keeps_them_all() {
        let view = files_view(
            &[user_place(), project_place()],
            &grouped(SidebarMode::Files, "project"),
        );

        let keys: Vec<&str> = view.sections.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["project"]);
        assert_eq!(counts(&view), [("user", 9), ("project", 1)]);
    }

    #[test]
    fn plugin_managed_and_synced_locations_are_read_only() {
        for (key, icon, expected) in [
            ("user", Icon::User, false),
            ("project", Icon::Project, false),
            ("memory", Icon::Memory, false),
            ("managed", Icon::Managed, true),
            ("synced", Icon::Synced, true),
            ("plugin:review-kit@example-tools", Icon::Plugin, true),
        ] {
            let location = place_in(key, "Label", icon, "/w/home/.claude", &[]);

            assert_eq!(location.is_read_only(), expected, "{key}");
        }
    }

    #[test]
    fn a_files_search_matches_the_path_below_the_root_and_narrows_the_folders() {
        let view = files_view(
            &[user_place(), project_place()],
            &searching(SidebarMode::Files, "ALPHA"),
        );

        assert_eq!(
            outline(&view.sections[0]),
            [
                ("rules", 0, RowKind::Folder),
                ("alpha.md", 1, RowKind::File)
            ]
        );
        assert_eq!(view.sections[0].count, 1);
        assert_eq!(view.sections[0].rows[0].figure, "1");
        assert_eq!(counts(&view), [("user", 1), ("project", 0)]);
    }

    #[test]
    fn a_files_search_matches_the_items_of_a_file() {
        let view = files_view(
            &[user_place()],
            &searching(SidebarMode::Files, "commit messages"),
        );

        assert_eq!(
            outline(&view.sections[0]),
            [
                ("rules", 0, RowKind::Folder),
                ("commit-messages.md", 1, RowKind::File)
            ]
        );
    }

    #[test]
    fn the_every_session_filter_keeps_the_files_with_an_item_that_loads_every_session() {
        let view = files_view(&[user_place()], &every_session(SidebarMode::Files));

        assert_eq!(view.sections[0].count, 3);
        assert_eq!(
            outline(&view.sections[0]),
            [
                ("rules", 0, RowKind::Folder),
                ("commit-messages.md", 1, RowKind::File),
                ("CLAUDE.md", 0, RowKind::File),
                ("settings.json", 0, RowKind::File),
            ]
        );
    }

    #[test]
    fn sorted_by_cost_files_are_one_flat_list_and_every_file_shows_its_folder() {
        let view = files_view(&[user_place()], &by_cost(SidebarMode::Files));

        assert_eq!(view.sections.len(), 1);
        let section = &view.sections[0];
        assert_eq!(
            (
                section.key.as_str(),
                section.title.as_deref(),
                section.count
            ),
            ("cost", None, 9)
        );
        let rows: Vec<(&str, u32, &str)> = section
            .rows
            .iter()
            .map(|row| (row.name.as_str(), row.depth, row.detail.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("CLAUDE.md", 0, "~/.claude"),
                ("commit-messages.md", 0, "~/.claude/rules"),
                ("settings.json", 0, "~/.claude"),
                ("notes.txt", 0, "~/.claude"),
                ("Zeta.md", 0, "~/.claude/rules"),
                ("alpha.md", 0, "~/.claude/rules"),
                ("SKILL.md", 0, "~/.claude/skills/release-notes"),
                ("collect.sh", 0, "~/.claude/skills/release-notes/scripts"),
                ("CLAUDE.md", 0, "~/shared"),
            ]
        );
    }

    #[test]
    fn location_counts_show_the_every_session_cost_while_sorted_by_cost() {
        let view = files_view(
            &[user_place(), project_place()],
            &by_cost(SidebarMode::Files),
        );

        assert_eq!(count_labels(&view), ["330", "0"]);
    }

    #[test]
    fn the_header_title_is_the_selected_group_or_all_items() {
        for (query, title) in [
            (query(SidebarMode::Sources), "All Items"),
            (query(SidebarMode::Types), "All Items"),
            (grouped(SidebarMode::Sources, "user"), "User (Default)"),
            (grouped(SidebarMode::Sources, "project"), "Project"),
            (
                grouped(SidebarMode::Sources, "plugin:review-kit@example-tools"),
                "review-kit",
            ),
            (grouped(SidebarMode::Types, "skill"), "Skills"),
            (grouped(SidebarMode::Types, "claude-md"), "Context Files"),
            (grouped(SidebarMode::Sources, "nowhere"), "All Items"),
        ] {
            assert_eq!(view(&query).title, title, "{query:?}");
        }
    }

    #[test]
    fn the_files_header_title_is_the_selected_location_or_all_locations() {
        let places = [user_place(), project_place()];

        for (query, title) in [
            (query(SidebarMode::Files), "All Locations"),
            (grouped(SidebarMode::Files, "user"), "User (Default)"),
            (grouped(SidebarMode::Files, "project"), "Project"),
        ] {
            assert_eq!(files_view(&places, &query).title, title, "{query:?}");
        }
    }

    #[test]
    fn the_item_subtitle_counts_what_loads_every_session_and_its_tokens() {
        for (query, subtitle) in [
            (
                query(SidebarMode::Sources),
                "4 of 8 load every session · 375 tokens",
            ),
            (
                query(SidebarMode::Types),
                "4 of 8 load every session · 375 tokens",
            ),
            (
                grouped(SidebarMode::Sources, "user"),
                "2 of 4 load every session · 320 tokens",
            ),
            (
                grouped(SidebarMode::Sources, "project"),
                "1 of 2 load every session · 30 tokens",
            ),
            (
                grouped(SidebarMode::Sources, "plugin:review-kit@example-tools"),
                "1 of 1 load every session · 25 tokens",
            ),
            (
                grouped(SidebarMode::Types, "skill"),
                "1 of 2 load every session · 30 tokens",
            ),
            (
                grouped(SidebarMode::Types, "claude-md"),
                "1 of 1 load every session · 200 tokens",
            ),
        ] {
            assert_eq!(view(&query).subtitle, subtitle, "{query:?}");
        }
    }

    #[test]
    fn the_subtitle_counts_the_whole_scope_whatever_the_search_and_the_filter_show() {
        let everything = "4 of 8 load every session · 375 tokens";

        for query in [
            searching(SidebarMode::Sources, "release"),
            searching(SidebarMode::Sources, "zzz"),
            every_session(SidebarMode::Sources),
            by_cost(SidebarMode::Types),
        ] {
            assert_eq!(view(&query).subtitle, everything, "{query:?}");
        }
        assert_eq!(
            view(&searching(SidebarMode::Sources, "zzz")).sections.len(),
            0
        );
    }

    #[test]
    fn a_scope_of_only_hooks_or_settings_counts_items_with_no_tokens() {
        let hook = |event: &str| {
            spec(
                item(Source::User, ItemType::Hook, event, event),
                0,
                0,
                ItemState::Active,
            )
        };
        let settings = spec(
            item(
                Source::ProjectLocal,
                ItemType::Settings,
                "settings.local.json",
                "settings.local.json",
            ),
            0,
            0,
            ItemState::Active,
        );
        for (specs, query, subtitle) in [
            (
                vec![hook("Stop"), hook("PreToolUse")],
                query(SidebarMode::Sources),
                "2 items",
            ),
            (vec![hook("Stop")], query(SidebarMode::Sources), "1 item"),
            (
                vec![hook("Stop"), hook("PreToolUse")],
                grouped(SidebarMode::Types, "hook"),
                "2 items",
            ),
            (
                vec![settings],
                grouped(SidebarMode::Sources, "project-local"),
                "1 item",
            ),
            (vec![], query(SidebarMode::Sources), "0 items"),
        ] {
            let (environment, scan) = environment(true, specs);

            let view = build(&environment, &scan, &[], &query);

            assert_eq!(view.subtitle, subtitle, "{query:?}");
        }
    }

    #[test]
    fn a_hook_among_items_that_cost_tokens_counts_as_one_of_them() {
        let (environment, scan) = environment(
            true,
            vec![
                spec(
                    item(Source::User, ItemType::Hook, "Stop", "Stop"),
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(Source::User, ItemType::Rule, "r", "R"),
                    7,
                    0,
                    ItemState::Active,
                ),
            ],
        );

        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        assert_eq!(view.subtitle, "1 of 2 load every session · 7 tokens");
    }

    #[test]
    fn the_files_subtitle_counts_files_in_the_location_or_in_all_of_them() {
        let places = [user_place(), project_place()];

        for (query, subtitle) in [
            (query(SidebarMode::Files), "10 files"),
            (grouped(SidebarMode::Files, "user"), "9 files"),
            (grouped(SidebarMode::Files, "project"), "1 file"),
            (searching(SidebarMode::Files, "alpha"), "10 files"),
            (every_session(SidebarMode::Files), "10 files"),
        ] {
            assert_eq!(files_view(&places, &query).subtitle, subtitle, "{query:?}");
        }
        assert_eq!(
            files_view(&[], &query(SidebarMode::Files)).subtitle,
            "0 files"
        );
    }

    #[test]
    fn a_list_view_serializes_its_title_and_subtitle() {
        let json = serde_json::to_value(view(&query(SidebarMode::Sources))).unwrap();

        assert_eq!(json["title"], "All Items");
        assert_eq!(json["subtitle"], "4 of 8 load every session · 375 tokens");
    }

    fn rule(slug: &str) -> Spec {
        spec(
            item(Source::User, ItemType::Rule, slug, slug),
            1,
            0,
            ItemState::Active,
        )
    }

    fn descriptions(section: &ListSection) -> Vec<&str> {
        section
            .rows
            .iter()
            .map(|row| row.description.as_str())
            .collect()
    }

    #[test]
    fn a_rule_without_a_description_says_when_it_loads() {
        let scoped = Item {
            paths: vec!["src/**/*.ts".into(), "docs/**".into()],
            ..item(Source::User, ItemType::Rule, "scoped", "scoped")
        };
        let (environment, scan) = environment(
            false,
            vec![rule("always"), spec(scoped, 1, 0, ItemState::Active)],
        );

        let view = build(
            &environment,
            &scan,
            &[],
            &grouped(SidebarMode::Sources, "user"),
        );

        assert_eq!(
            descriptions(&view.sections[0]),
            [
                "Loads every session",
                "Loads when Claude works with src/**/*.ts, docs/**"
            ]
        );
        assert_eq!(view.sections[0].note, None);
    }

    #[test]
    fn rows_that_share_their_load_text_leave_it_to_the_group_note() {
        let own = spec(
            described(
                item(Source::User, ItemType::Rule, "own", "own"),
                "Keeps commit messages short",
            ),
            1,
            0,
            ItemState::Active,
        );
        let gone = shadowed(
            spec(
                item(Source::User, ItemType::Rule, "gone", "gone"),
                1,
                0,
                ItemState::Shadowed,
            ),
            "project/rule/gone",
        );
        let (environment, scan) = environment(false, vec![rule("a"), rule("b"), own, gone]);

        for query in [
            grouped(SidebarMode::Sources, "user"),
            query(SidebarMode::Types),
        ] {
            let view = build(&environment, &scan, &[], &query);

            let section = view
                .sections
                .iter()
                .find(|section| section.key == "rule")
                .unwrap();
            assert_eq!(section.note.as_deref(), Some("Loads every session"));
            assert_eq!(
                descriptions(section),
                ["", "", "Keeps commit messages short", "Shadowed"],
                "{query:?}"
            );
        }
    }

    #[test]
    fn one_row_or_different_texts_share_no_group_note() {
        let (one, one_scan) = environment(false, vec![rule("a")]);
        let (mixed, mixed_scan) = environment(
            false,
            vec![
                rule("a"),
                spec(
                    item(Source::User, ItemType::Skill, "s", "s"),
                    1,
                    0,
                    ItemState::Active,
                ),
            ],
        );

        let alone = build(&one, &one_scan, &[], &query(SidebarMode::Types));
        let apart = build(&mixed, &mixed_scan, &[], &query(SidebarMode::Types));

        assert_eq!(alone.sections[0].note, None);
        assert_eq!(descriptions(&alone.sections[0]), ["Loads every session"]);
        assert!(apart.sections.iter().all(|section| section.note.is_none()));
    }

    fn note_of(source: Source, item_type: ItemType, count: usize) -> Option<String> {
        let specs = (0..count)
            .map(|n| {
                let slug = format!("i{n}");
                spec(
                    item(source.clone(), item_type, &slug, &slug),
                    1,
                    0,
                    ItemState::Active,
                )
            })
            .collect();
        let (environment, scan) = environment(true, specs);

        build(&environment, &scan, &[], &query(SidebarMode::Sources)).sections[0]
            .note
            .clone()
    }

    #[test]
    fn a_source_section_notes_what_the_source_is_except_user_and_project() {
        for (source, item_type, expected) in [
            (Source::User, ItemType::Rule, None),
            (Source::Project, ItemType::Rule, None),
            (
                Source::Managed,
                ItemType::Rule,
                Some("Set by your organization · read-only"),
            ),
            (
                Source::Synced,
                ItemType::Rule,
                Some("From your Claude account · read-only"),
            ),
            (
                Source::ProjectLocal,
                ItemType::Rule,
                Some("Only you · not shared"),
            ),
            (
                Source::Memory,
                ItemType::Rule,
                Some("Notes Claude keeps for this project"),
            ),
            (plugin(), ItemType::Rule, Some("Plugin · read-only")),
            (
                Source::Connectors,
                ItemType::McpServer,
                Some("From claude mcp list"),
            ),
        ] {
            assert_eq!(
                note_of(source.clone(), item_type, 1).as_deref(),
                expected,
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_source_section_adds_the_text_its_rows_share_to_its_own_note() {
        for (source, item_type, expected) in [
            (Source::User, ItemType::Rule, "Loads every session"),
            (
                Source::ProjectLocal,
                ItemType::Settings,
                "Only you · not shared · Not loaded into context",
            ),
            (
                plugin(),
                ItemType::Agent,
                "Plugin · read-only · Its description loads every session; it runs in its own context",
            ),
        ] {
            assert_eq!(
                note_of(source.clone(), item_type, 2).as_deref(),
                Some(expected),
                "{source:?}"
            );
        }
    }

    fn connector_row(config: serde_json::Value) -> ListRow {
        let connector = Item {
            config: Some(config),
            ..item(Source::Connectors, ItemType::McpServer, "notion", "notion")
        };
        let (environment, scan) =
            environment(false, vec![spec(connector, 10, 0, ItemState::Active)]);
        let view = build(&environment, &scan, &[], &query(SidebarMode::Sources));

        row(&view, "connectors/mcp-server/notion").clone()
    }

    #[test]
    fn a_connector_row_says_what_kind_it_is_its_status_and_its_issue() {
        for (config, text, warning) in [
            (
                json!({ "transport": "connector", "status": "Connected", "health": "ok" }),
                "claude.ai connector · Connected",
                false,
            ),
            (
                json!({ "transport": "stdio", "status": "Connected" }),
                "Built-in · Connected",
                false,
            ),
            (
                json!({ "transport": "connector" }),
                "claude.ai connector",
                false,
            ),
            (json!({}), "Built-in", false),
            (
                json!({
                    "transport": "http",
                    "status": "Failed to connect",
                    "health": "failed",
                    "issue": "timeout",
                }),
                "Built-in · Failed to connect · timeout",
                true,
            ),
            (
                json!({
                    "transport": "connector",
                    "status": "Needs authentication",
                    "health": "warning",
                    "issue": "sign in again",
                }),
                "claude.ai connector · Needs authentication · sign in again",
                false,
            ),
        ] {
            let row = connector_row(config.clone());

            assert_eq!(
                (row.description.as_str(), row.warning),
                (text, warning),
                "{config}"
            );
        }
    }

    #[test]
    fn a_row_serializes_warning_only_when_it_is_one() {
        let failed = connector_row(json!({ "status": "Failed", "health": "failed" }));
        let fine = connector_row(json!({ "status": "Connected", "health": "ok" }));

        assert_eq!(serde_json::to_value(&failed).unwrap()["warning"], true);
        assert!(
            serde_json::to_value(&fine)
                .unwrap()
                .get("warning")
                .is_none()
        );
    }

    const FORMAT_SH: &str = "/w/home/.claude/hooks/format.sh";

    fn hook(event: &str, command: &str, state: ItemState) -> Spec {
        spec(
            described(item(Source::User, ItemType::Hook, event, event), command),
            1,
            0,
            state,
        )
    }

    fn user_files(files: &[&str]) -> Location {
        place_in("user", "User", Icon::User, "/w/home/.claude", files)
    }

    fn role_of(specs: Vec<Spec>, place: Location, file: &str) -> (String, Option<Load>) {
        let (environment, scan) = environment(true, specs);
        let view = build(&environment, &scan, &[place], &query(SidebarMode::Files));
        let row = row(&view, &format!("file:{file}"));

        (row.description.clone(), row.load)
    }

    #[test]
    fn a_script_a_hook_command_names_is_run_by_that_hook_however_the_path_is_written() {
        for command in [
            FORMAT_SH,
            "~/.claude/hooks/format.sh",
            "$HOME/.claude/hooks/format.sh",
            "${HOME}/.claude/hooks/format.sh",
            "\"$HOME/.claude/hooks/format.sh\" --fast",
            "'${HOME}/.claude/hooks/format.sh'",
            "bash /w/home/.claude/hooks/format.sh; echo done",
        ] {
            let role = role_of(
                vec![hook("Stop", command, ItemState::Active)],
                user_files(&[FORMAT_SH]),
                FORMAT_SH,
            );

            assert_eq!(
                role,
                ("Run by the Stop hook".to_string(), None),
                "{command}"
            );
        }
    }

    #[test]
    fn project_and_plugin_roots_resolve_in_hook_commands_of_their_own_location_only() {
        let project = |key: &str| {
            place_in(
                key,
                "Project",
                Icon::Project,
                PROJECT,
                &["/w/home/projects/app/scripts/lint.sh"],
            )
        };
        let plugin_place = place_in(
            "plugin:review-kit@example-tools",
            "review-kit",
            Icon::Plugin,
            "/w/home/.claude/plugins/review-kit",
            &["/w/home/.claude/plugins/review-kit/scripts/check.sh"],
        );
        let lint = "/w/home/projects/app/scripts/lint.sh";
        let check = "/w/home/.claude/plugins/review-kit/scripts/check.sh";
        let run = ("Run by the Stop hook".to_string(), None);
        let none = (super::NOT_LOADED.to_string(), None);

        for (command, place, file, expected) in [
            (
                "$CLAUDE_PROJECT_DIR/scripts/lint.sh",
                project("project"),
                lint,
                &run,
            ),
            (
                "\"${CLAUDE_PROJECT_DIR}/scripts/lint.sh\"",
                project("project-local"),
                lint,
                &run,
            ),
            (
                "$CLAUDE_PLUGIN_ROOT/scripts/check.sh",
                plugin_place.clone(),
                check,
                &run,
            ),
            (
                "${CLAUDE_PLUGIN_ROOT}/scripts/check.sh",
                plugin_place.clone(),
                check,
                &run,
            ),
            (
                "$CLAUDE_PLUGIN_ROOT/scripts/lint.sh",
                project("project"),
                lint,
                &none,
            ),
            (
                "$CLAUDE_PROJECT_DIR/scripts/check.sh",
                plugin_place,
                check,
                &none,
            ),
            (
                "$CLAUDE_PROJECT_DIR/hooks/format.sh",
                user_files(&[FORMAT_SH]),
                FORMAT_SH,
                &none,
            ),
        ] {
            let role = role_of(vec![hook("Stop", command, ItemState::Active)], place, file);

            assert_eq!(&role, expected, "{command}");
        }
    }

    #[test]
    fn a_script_only_a_longer_path_or_an_inactive_hook_names_is_not_run_by_any_hook() {
        for (command, state) in [
            ("/w/home/.claude/hooks/format.sh.bak", ItemState::Active),
            ("/w/home/.claude/hooks/format.sh2 --fast", ItemState::Active),
            ("/w/home/.claude/hooks/other.sh", ItemState::Active),
            (FORMAT_SH, ItemState::Shadowed),
            (FORMAT_SH, ItemState::NeedsApproval),
        ] {
            let role = role_of(
                vec![hook("Stop", command, state)],
                user_files(&[FORMAT_SH]),
                FORMAT_SH,
            );

            assert_eq!(
                role,
                (super::NOT_LOADED.to_string(), None),
                "{command} {state:?}"
            );
        }
    }

    #[test]
    fn a_hook_names_the_event_it_runs_on() {
        let role = role_of(
            vec![
                hook("Stop", "/w/home/.claude/hooks/other.sh", ItemState::Active),
                hook("PostToolUse", FORMAT_SH, ItemState::Active),
            ],
            user_files(&[FORMAT_SH]),
            FORMAT_SH,
        );

        assert_eq!(role.0, "Run by the PostToolUse hook");
    }

    #[test]
    fn a_file_a_loaded_import_names_says_which_item_imports_it_and_how_that_loads() {
        for (state, every_session, when_used, text, load) in [
            (
                ItemState::Active,
                200,
                0,
                "Imported by Commit messages · Every session",
                Some(Load::EverySession),
            ),
            (
                ItemState::Active,
                0,
                40,
                "Imported by Commit messages · When used",
                Some(Load::WhenUsed),
            ),
            (
                ItemState::Shadowed,
                5,
                0,
                "Imported by Commit messages · Not in context",
                None,
            ),
        ] {
            let importer = Item {
                imports: vec![import("docs/a.md", ImportState::Loaded, "x", vec![])],
                ..item(
                    Source::User,
                    ItemType::Rule,
                    "commit-messages",
                    "Commit messages",
                )
            };

            let role = role_of(
                vec![spec(importer, every_session, when_used, state)],
                user_files(&["/w/home/.claude/docs/a.md"]),
                "/w/home/.claude/docs/a.md",
            );

            assert_eq!(role, (text.to_string(), load), "{state:?} {every_session}");
        }
    }

    #[test]
    fn nested_imports_belong_to_the_item_and_broken_ones_to_nobody() {
        let claude_md = Item {
            imports: vec![import(
                "docs/glossary.md",
                ImportState::Loaded,
                "x",
                vec![
                    import("docs/deep.md", ImportState::Loaded, "x", vec![]),
                    import("docs/missing.md", ImportState::Missing, "", vec![]),
                ],
            )],
            ..item(Source::User, ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md")
        };
        let files = [
            "/w/home/.claude/docs/glossary.md",
            "/w/home/.claude/docs/deep.md",
            "/w/home/.claude/docs/missing.md",
        ];

        for (file, text) in [
            (files[0], "Imported by CLAUDE.md · Every session"),
            (files[1], "Imported by CLAUDE.md · Every session"),
            (files[2], super::NOT_LOADED),
        ] {
            let role = role_of(
                vec![spec(claude_md.clone(), 200, 0, ItemState::Active)],
                user_files(&files),
                file,
            );

            assert_eq!(role.0, text, "{file}");
        }
    }

    #[test]
    fn a_skills_text_files_load_when_used_and_its_other_files_do_not_load() {
        let folder = "/w/home/.claude/skills/release-notes";
        let skill = Item {
            extra_files: vec![
                PathBuf::from(format!("{folder}/template.md")),
                PathBuf::from(format!("{folder}/REFERENCE.TXT")),
                PathBuf::from(format!("{folder}/scripts/collect.sh")),
            ],
            ..at(
                item(
                    Source::User,
                    ItemType::Skill,
                    "release-notes",
                    "Release notes",
                ),
                &format!("{folder}/SKILL.md"),
            )
        };
        let files = [
            format!("{folder}/SKILL.md"),
            format!("{folder}/template.md"),
            format!("{folder}/REFERENCE.TXT"),
            format!("{folder}/scripts/collect.sh"),
        ];
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let read = (
            "Part of skill Release notes · read when the skill needs it".to_string(),
            Some(Load::WhenUsed),
        );
        let run = (
            "Part of skill Release notes · used when the skill runs it".to_string(),
            None,
        );

        let item_file = (
            "Skill · Every session".to_string(),
            Some(Load::EverySession),
        );

        for (file, expected) in [
            (files[1], &read),
            (files[2], &read),
            (files[3], &run),
            (files[0], &item_file),
        ] {
            let role = role_of(
                vec![spec(skill.clone(), 30, 900, ItemState::Active)],
                user_files(&files),
                file,
            );

            assert_eq!(&role, expected, "{file}");
        }
    }

    fn sized(location: Location, sizes: &[(&str, u64)]) -> Location {
        Location {
            sizes: sizes
                .iter()
                .map(|(path, bytes)| (PathBuf::from(*path), *bytes))
                .collect(),
            ..location
        }
    }

    #[test]
    fn a_file_no_item_stands_for_shows_its_size_and_a_file_with_items_its_tokens() {
        let place = sized(
            user_place(),
            &[
                ("/w/home/.claude/notes.txt", 440),
                (
                    "/w/home/.claude/skills/release-notes/scripts/collect.sh",
                    2_900,
                ),
                ("/w/home/shared/CLAUDE.md", 1_200_000),
                ("/w/home/.claude/CLAUDE.md", 5_000),
            ],
        );

        let view = files_view(&[place], &query(SidebarMode::Files));

        for (id, figure) in [
            ("file:/w/home/.claude/notes.txt", "440 B"),
            (
                "file:/w/home/.claude/skills/release-notes/scripts/collect.sh",
                "2.9 KB",
            ),
            ("file:/w/home/shared/CLAUDE.md", "1.2 MB"),
            ("file:/w/home/.claude/CLAUDE.md", "200"),
            ("file:/w/home/.claude/rules/alpha.md", ""),
        ] {
            assert_eq!(row(&view, id).figure, figure, "{id}");
        }
    }

    #[test]
    fn a_files_row_serializes_its_load_only_when_a_file_has_one() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let loading = serde_json::to_value(row(&view, "file:/w/home/.claude/CLAUDE.md")).unwrap();
        let idle = serde_json::to_value(row(&view, "file:/w/home/.claude/notes.txt")).unwrap();

        assert_eq!(loading["load"], "everySession");
        assert!(idle.get("load").is_none());
        assert_eq!(idle["description"], super::NOT_LOADED);
        assert_eq!(idle["detail"], "");
        assert_eq!(
            [Load::EverySession, Load::WhenUsed].map(|load| serde_json::to_value(load).unwrap()),
            [json!("everySession"), json!("whenUsed")]
        );
    }

    #[test]
    fn files_and_folders_of_the_owners_locations_offer_new_file_and_others_do_not() {
        let project = place_in(
            "project",
            "Project",
            Icon::Project,
            PROJECT,
            &[
                "/w/home/projects/app/CLAUDE.md",
                "/w/home/projects/app/.claude/rules/style.md",
            ],
        );
        let managed = place_in(
            "managed",
            "Managed",
            Icon::Managed,
            "/w/managed",
            &["/w/managed/managed-settings.json"],
        );

        let view = files_view(
            &[user_place(), project, managed],
            &query(SidebarMode::Files),
        );

        for (id, expected) in [
            ("file:/w/home/.claude/notes.txt", true),
            ("file:/w/home/.claude/rules/alpha.md", true),
            ("folder:/w/home/.claude/rules", true),
            ("file:/w/home/shared/CLAUDE.md", false),
            ("file:/w/home/projects/app/CLAUDE.md", false),
            ("folder:/w/home/projects/app/.claude", true),
            ("folder:/w/home/projects/app/.claude/rules", true),
            ("file:/w/home/projects/app/.claude/rules/style.md", true),
            ("file:/w/managed/managed-settings.json", false),
        ] {
            assert_eq!(row(&view, id).new_file, expected, "{id}");
        }
    }

    #[test]
    fn a_row_serializes_new_file_only_when_true() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let offering = serde_json::to_value(row(&view, "folder:/w/home/.claude/rules")).unwrap();
        let outside = serde_json::to_value(row(&view, "file:/w/home/shared/CLAUDE.md")).unwrap();

        assert_eq!(offering["newFile"], true);
        assert!(outside.get("newFile").is_none());
    }

    #[test]
    fn item_and_import_rows_never_offer_new_file() {
        for mode in [SidebarMode::Sources, SidebarMode::Types] {
            let view = view(&query(mode));

            let rows: Vec<&ListRow> = view
                .sections
                .iter()
                .flat_map(|section| &section.rows)
                .collect();
            assert!(!rows.is_empty());
            assert!(rows.iter().all(|row| !row.new_file), "{mode:?}");
        }
    }

    #[test]
    fn a_source_note_gives_the_folder_of_user_and_project_and_a_section_note_leaves_them_out() {
        let (environment, _) = sample();
        let (closed, _) = environment_without_project();
        let mut pending = environment.clone();
        pending.connectors_pending = true;

        for (source, note, section) in [
            (Source::User, "~/.claude", None),
            (Source::Project, "~/projects/app", None),
            (
                Source::Managed,
                "Set by your organization · read-only",
                Some("Set by your organization · read-only"),
            ),
            (
                Source::Synced,
                "From your Claude account · read-only",
                Some("From your Claude account · read-only"),
            ),
            (
                Source::ProjectLocal,
                "Only you · not shared",
                Some("Only you · not shared"),
            ),
            (
                Source::Memory,
                "Notes Claude keeps for this project",
                Some("Notes Claude keeps for this project"),
            ),
            (plugin(), "Plugin · read-only", Some("Plugin · read-only")),
            (
                Source::Connectors,
                "From claude mcp list",
                Some("From claude mcp list"),
            ),
        ] {
            assert_eq!(
                labels::source_note(&source, &environment),
                note,
                "{source:?}"
            );
            assert_eq!(
                labels::section_note(&source, &environment).as_deref(),
                section,
                "{source:?}"
            );
        }
        assert_eq!(labels::source_note(&Source::Project, &closed), "");
        assert_eq!(
            labels::section_note(&Source::Connectors, &pending).as_deref(),
            Some("Checking MCP servers…")
        );
    }

    fn environment_without_project() -> (Environment, Scan) {
        environment(false, vec![])
    }

    #[test]
    fn folders_and_imports_have_no_second_line() {
        let sources = view(&query(SidebarMode::Sources));
        let files = files_view(&[user_place()], &query(SidebarMode::Files));

        let glossary = format!("import:{CLAUDE_MD}:/w/home/.claude/docs/glossary.md");
        assert_eq!(row(&sources, &glossary).description, "");
        assert_eq!(row(&files, "folder:/w/home/.claude/rules").description, "");
    }
}
