//! The main window's sidebar and item list, built from the open environment for a mode (Sources / Types / Files),
//! a sidebar group, a search and the every-session filter. Pure: `build` takes the resolved environment, its scan
//! and the locations' files (`files::locations` reads them); the page only renders the result (ADR 0001).

pub mod commands;
mod files;
mod filter;
mod rows;
mod sections;
mod sidebar;
pub mod summary;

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

pub use files::{Location, locations};
pub use rows::{
    NOT_LOADED, NestedImport, file_id, import_problem, import_row_id, item_places, nested_imports,
    source_icon, state_reason, type_icon,
};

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
    /// All Items (All Locations in Files mode): the row above the groups, counting everything they count.
    pub all: SidebarGroup,
    pub sidebar: Vec<SidebarSection>,
    pub sections: Vec<ListSection>,
    /// Set when no row shows: why, and which narrowing to clear.
    pub empty: Option<EmptyList>,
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

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    Item,
    /// A file a CLAUDE.md, rule or memory note imports, nested below it.
    Import,
    /// A folder of the file tree; it folds what is below it.
    Folder,
    File,
}

/// Which icon a sidebar group or a row shows.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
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
    /// The muted text after the name: the slug, why the row is grayed, or what a file is.
    pub detail: String,
    /// Nesting below the section (imports, folders).
    pub depth: u32,
    /// The one number: the every-session cost (a folder: its file count); empty for none.
    pub figure: String,
    /// `+1.2k when used`, shown on the selected row only.
    pub when_used: Option<String>,
    /// Shadowed, waiting for approval, not the chosen style, a broken import.
    pub dimmed: bool,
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

/// The sidebar and the list for `query`; Files mode reads the locations' folders first.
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
    build(environment, scan, &found, query)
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
    let empty = sections
        .iter()
        .all(|section| section.rows.is_empty())
        .then(|| empty_list(environment, query));
    ListView {
        all,
        sidebar,
        sections: sections
            .into_iter()
            .filter(|section| !section.rows.is_empty())
            .collect(),
        empty,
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
        rows::CONNECTORS_PENDING.into()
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
        };
        let scan = Scan {
            items: specs.into_iter().map(|spec| spec.0).collect(),
            problems: Vec::new(),
            connectors_pending: false,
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
                ("user", Some("User"), Some("~/.claude"), 4),
                ("project", Some("Project"), Some("~/projects/app"), 2),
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
                (
                    "claude-md",
                    Some("Context Files"),
                    Some("Load every session"),
                    1
                ),
                (
                    "rule",
                    Some("Rules"),
                    Some("Load every session, or when matching files are read"),
                    1
                ),
                (
                    "skill",
                    Some("Skills"),
                    Some("Descriptions load every session, the rest when used"),
                    1
                ),
                (
                    "output-style",
                    Some("Output Styles"),
                    Some("The chosen style loads every session"),
                    1
                ),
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
                ("user", Some("User"), Some("~/.claude")),
                ("project", Some("Project"), Some("~/projects/app")),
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
                    "Not loaded: Claude Code follows imports only 5 deep",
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

        let rows: Vec<(&str, &str, bool, &str, Option<&str>)> = [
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
                row.dimmed,
                row.figure.as_str(),
                row.when_used.as_deref(),
            )
        })
        .collect();
        assert_eq!(
            rows,
            [
                (CLAUDE_MD, "", false, "200", None),
                (COMMIT_RULE, "commit-messages", false, "120", None),
                (
                    USER_SKILL,
                    "Shadowed by Release notes (Project)",
                    true,
                    "30",
                    Some("+900 when used")
                ),
                (STYLE, "Not the chosen output style", true, "15", None),
                (
                    PROJECT_SKILL,
                    "release-notes",
                    false,
                    "30",
                    Some("+1.2k when used")
                ),
                (
                    SERVER,
                    "Waiting for approval in Claude Code",
                    true,
                    "80",
                    None
                ),
                (LOCAL_SETTINGS, "", false, "", None),
                (
                    AGENT,
                    "review-kit:security-auditor",
                    false,
                    "25",
                    Some("+600 when used")
                ),
            ]
        );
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
        assert_eq!(row.detail, "Shadowed");
        assert!(row.dimmed);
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
                (SERVER, "Project · Waiting for approval in Claude Code"),
                (STYLE, "User · Not the chosen output style"),
                (USER_SKILL, "User · Shadowed by Release notes (Project)"),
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
        assert_eq!(notes.detail, super::rows::NOT_LOADED);
        assert_eq!(notes.tooltip.as_deref(), Some(super::rows::NOT_LOADED));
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
                claude_md.figure.as_str(),
                claude_md.dimmed
            ),
            (Icon::ClaudeMd, "Context file", "200", false)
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
                settings.figure.as_str(),
                settings.dimmed
            ),
            (Icon::Settings, "Settings file, Hook", "10", false)
        );
    }

    #[test]
    fn a_file_whose_items_all_fail_to_load_is_dimmed_with_the_reason_and_costs_nothing() {
        let view = files_view(&[user_place()], &query(SidebarMode::Files));

        let skill = row(&view, "file:/w/home/.claude/skills/release-notes/SKILL.md");

        assert!(skill.dimmed);
        assert_eq!(skill.detail, "Shadowed");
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
    fn sorted_by_cost_files_are_one_flat_list_and_files_without_items_show_their_folder() {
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
                ("CLAUDE.md", 0, "Context file"),
                ("commit-messages.md", 0, "Rule"),
                ("settings.json", 0, "Settings file, Hook"),
                ("notes.txt", 0, "~/.claude"),
                ("Zeta.md", 0, "~/.claude/rules"),
                ("alpha.md", 0, "~/.claude/rules"),
                ("SKILL.md", 0, "Shadowed"),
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
}
