//! Finding what the command line names (ADR 0009): an item by its type and name, a file's row, the list query a
//! filter word stands for, and the row the window then selects. Pure; `remote` reads the environment.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::environment::{EnvItem, Environment, ItemState};
use crate::error::{AppError, AppResult};
use crate::list::{ListQuery, ListRow, ListView, Places, RowKind, SidebarSection, item_places};
use crate::scan::{type_info, type_named};
use crate::store::ui::SidebarMode;

/// A row for the window to select, as Go To selects an item.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct RowTarget {
    /// The row id in Sources and Types mode (an item), or in Files mode (a file).
    pub id: String,
    pub places: Places,
    /// It loads into every session, so "Every Session Only" keeps it.
    pub every_session: bool,
}

impl RowTarget {
    pub fn item(item: &EnvItem) -> Self {
        Self {
            id: item.id.clone(),
            places: item_places(item),
            every_session: item.loads_every_session(),
        }
    }

    /// A row of Files mode; it is its own file row.
    pub fn file(row: &ListRow) -> Self {
        Self {
            id: row.id.clone(),
            places: Places {
                file: Some(row.id.clone()),
                ..row.places.clone()
            },
            every_session: row_loads_every_session(row),
        }
    }

    /// An import nested below its item in Sources and Types mode; Files mode lists no row for it.
    pub fn import(row: &ListRow) -> Self {
        Self {
            id: row.id.clone(),
            places: Places {
                item: Some(row.id.clone()),
                file: None,
                ..row.places.clone()
            },
            every_session: row_loads_every_session(row),
        }
    }
}

/// A list row has a figure only when it costs every session, and is dimmed when it doesn't load.
fn row_loads_every_session(row: &ListRow) -> bool {
    !row.figure.is_empty() && !row.dimmed
}

/// The item of the type with id `type_id` whose name, slug (a plugin's without its `plugin:` prefix too) or id is
/// `name`, ignoring case; of several, the one that loads, else the first in source order.
pub fn item_named<'a>(
    environment: &'a Environment,
    type_id: &str,
    name: &str,
) -> AppResult<&'a EnvItem> {
    let name = name.trim();
    let matches: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| type_info(item.item_type).id == type_id)
        .filter(|item| {
            let bare_slug = item.slug.rsplit(':').next().unwrap_or_default();
            [
                item.name.as_str(),
                item.slug.as_str(),
                bare_slug,
                item.id.as_str(),
            ]
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(name))
        })
        .collect();
    matches
        .iter()
        .find(|item| item.state == ItemState::Active)
        .or(matches.first())
        .copied()
        .ok_or_else(|| {
            let label = type_named(type_id).map_or(type_id, |info| info.label);
            AppError::NotFound(format!("No {label} named “{name}” in this environment"))
        })
}

/// The row of `view` for the file at `path` (an item's own file counts), not a folder's.
pub fn file_row<'a>(view: &'a ListView, path: &Path) -> AppResult<&'a ListRow> {
    let canonical = path.canonicalize().ok();
    view.sections
        .iter()
        .flat_map(|section| &section.rows)
        .filter(|row| row.kind != RowKind::Folder)
        .find(|row| {
            row.path.as_deref().is_some_and(|row_path| {
                row_path == path
                    || canonical.as_deref().is_some_and(|canonical| {
                        row_path.canonicalize().ok().as_deref() == Some(canonical)
                    })
            })
        })
        .ok_or_else(|| {
            AppError::NotFound(format!("No file at {} in this environment", path.display()))
        })
}

/// The row to select for the file at `path`, and the mode it lives in: its row of `files` (Files mode), else an
/// import of `sources` (Sources mode) that names it, built only when Files mode lists no such file.
pub fn file_target(
    files: &ListView,
    sources: impl FnOnce() -> ListView,
    path: &Path,
) -> AppResult<(RowTarget, SidebarMode)> {
    match file_row(files, path) {
        Ok(row) => Ok((RowTarget::file(row), SidebarMode::Files)),
        Err(not_found) => {
            let sources = sources();
            let row = file_row(&sources, path)
                .ok()
                .filter(|row| row.kind == RowKind::Import)
                .ok_or(not_found)?;
            Ok((RowTarget::import(row), SidebarMode::Sources))
        }
    }
}

/// The list query for `mode` narrowed by `filter`: a sidebar group of `sidebar` whose key or label it is (a type
/// alias in Types mode), else the words to search for; no filter lists everything.
pub fn list_query(
    mode: SidebarMode,
    filter: Option<&str>,
    sidebar: &[SidebarSection],
) -> ListQuery {
    let filter = filter.map(str::trim).filter(|filter| !filter.is_empty());
    let Some(filter) = filter else {
        return ListQuery {
            mode,
            ..ListQuery::default()
        };
    };
    let alias = if mode == SidebarMode::Types {
        type_named(filter).map(|info| info.id)
    } else {
        None
    };
    let group = sidebar
        .iter()
        .flat_map(|section| &section.groups)
        .find(|group| {
            group.key.eq_ignore_ascii_case(filter)
                || group.label.eq_ignore_ascii_case(filter)
                || alias == Some(group.key.as_str())
        });
    match group {
        Some(group) => ListQuery {
            mode,
            group: Some(group.key.clone()),
            ..ListQuery::default()
        },
        None => ListQuery {
            mode,
            search: filter.to_string(),
            ..ListQuery::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    use super::*;
    use crate::cost::Cost;
    use crate::environment::selection::Selection;
    use crate::list::view_for;
    use crate::scan::{ItemType, Scan, Source};
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    struct Demo {
        _dir: tempfile::TempDir,
        world: DemoWorld,
    }

    fn demo() -> Demo {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        Demo { _dir: dir, world }
    }

    impl Demo {
        fn read<R>(&self, view: impl FnOnce(&Environment, &Scan, &Selection) -> R) -> R {
            let selection = Selection {
                profile: self.world.default_profile().dir().to_path_buf(),
                project: Some(self.world.northwind()),
            };
            listed_environment(self.world.paths(), selection).with_scan(
                self.world.paths(),
                16_000,
                |environment, scan, selection| view(&environment, scan, selection),
            )
        }

        fn environment(&self) -> Environment {
            self.read(|environment, _, _| environment.clone())
        }

        fn list(&self, mode: SidebarMode) -> ListView {
            self.read(|environment, scan, selection| {
                let query = ListQuery {
                    mode,
                    ..ListQuery::default()
                };
                view_for(self.world.paths(), selection, environment, scan, &query)
            })
        }
    }

    fn by_slug<'a>(environment: &'a Environment, item_type: ItemType, slug: &str) -> &'a EnvItem {
        environment
            .items
            .iter()
            .find(|item| item.item_type == item_type && item.slug == slug)
            .unwrap_or_else(|| panic!("no {item_type:?} `{slug}`"))
    }

    fn with_state(environment: &Environment, id: &str, state: ItemState) -> Environment {
        let mut changed = environment.clone();
        for item in changed.items.iter_mut().filter(|item| item.id == id) {
            item.state = state;
        }
        changed
    }

    fn list_row(figure: &str, dimmed: bool, places: Places) -> ListRow {
        ListRow {
            id: "file:/w/home/.claude/notes.md".into(),
            path: Some(PathBuf::from("/w/home/.claude/notes.md")),
            kind: RowKind::File,
            icon: crate::list::Icon::File,
            name: "notes.md".into(),
            detail: String::new(),
            description: String::new(),
            warning: false,
            load: None,
            new_file: false,
            removable: false,
            plugin: None,
            winner: None,
            depth: 0,
            figure: figure.into(),
            when_used: None,
            dimmed,
            reason: None,
            tooltip: None,
            places,
            operations: Vec::new(),
            category: None,
        }
    }

    fn places() -> Places {
        Places {
            sources: Some("user".into()),
            types: Some("rule".into()),
            files: Some("user".into()),
            item: Some("user/rule/notes".into()),
            file: None,
        }
    }

    fn query(mode: SidebarMode, group: Option<&str>, search: &str) -> ListQuery {
        ListQuery {
            mode,
            group: group.map(String::from),
            search: search.into(),
            ..ListQuery::default()
        }
    }

    #[test]
    fn an_item_is_found_by_name_slug_or_id_in_any_case() {
        let demo = demo();
        let environment = demo.environment();
        let server = by_slug(&environment, ItemType::McpServer, "docs-search");

        for text in [
            server.name.clone(),
            server.slug.clone(),
            server.id.clone(),
            server.name.to_uppercase(),
            server.id.to_uppercase(),
            format!("  {}  ", server.slug),
        ] {
            assert_eq!(
                item_named(&environment, "mcp-server", &text).unwrap().id,
                server.id,
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_plugin_item_is_found_by_its_slug_without_the_plugin_prefix() {
        let demo = demo();
        let environment = demo.environment();
        let agent = environment
            .items
            .iter()
            .find(|item| {
                item.item_type == ItemType::Agent && matches!(item.source, Source::Plugin { .. })
            })
            .unwrap();
        assert!(agent.slug.contains(':'), "{}", agent.slug);
        let bare = agent.slug.rsplit(':').next().unwrap();

        assert_eq!(
            item_named(&environment, "agent", bare).unwrap().id,
            agent.id
        );
    }

    #[test]
    fn of_several_matches_the_one_that_loads_wins() {
        let demo = demo();
        let environment = demo.environment();
        let active = by_slug(&environment, ItemType::McpServer, "docs-search").clone();
        let mut shadowed = active.clone();
        shadowed.id = format!("{}-copy", active.id);
        shadowed.state = ItemState::Shadowed;
        let mut both = environment.clone();
        both.items.insert(0, shadowed.clone());

        let found = item_named(&both, "mcp-server", &active.name).unwrap();

        assert_eq!(found.id, active.id);
    }

    #[test]
    fn when_nothing_loads_the_first_match_in_source_order_is_returned() {
        let demo = demo();
        let environment = demo.environment();
        let active = by_slug(&environment, ItemType::McpServer, "docs-search").clone();
        let mut copy = active.clone();
        copy.id = format!("{}-copy", active.id);
        let mut both = environment.clone();
        both.items.push(copy);
        let both = with_state(&both, &active.id, ItemState::Shadowed);
        let both = with_state(&both, &format!("{}-copy", active.id), ItemState::Shadowed);

        let found = item_named(&both, "mcp-server", &active.name).unwrap();

        assert_eq!(found.id, active.id);
    }

    #[test]
    fn an_unknown_name_is_not_found_with_the_types_label() {
        let demo = demo();
        let environment = demo.environment();

        let err = item_named(&environment, "skill", "  nope ").unwrap_err();

        assert!(
            matches!(&err, AppError::NotFound(m) if m == "No Skill named “nope” in this environment"),
            "{err:?}"
        );
    }

    #[test]
    fn another_types_item_with_the_same_name_does_not_match() {
        let demo = demo();
        let environment = demo.environment();
        let server = by_slug(&environment, ItemType::McpServer, "docs-search");

        let err = item_named(&environment, "skill", &server.name).unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::NotFound);
    }

    #[test]
    fn a_files_row_is_found_by_its_path() {
        let demo = demo();
        let view = demo.list(SidebarMode::Files);
        let path = demo.world.northwind().join("CLAUDE.md");

        let row = file_row(&view, &path).unwrap();

        assert_eq!(row.path.as_deref(), Some(path.as_path()));
        assert_eq!(row.kind, RowKind::File);
    }

    #[test]
    fn an_items_own_file_counts_as_its_row() {
        let demo = demo();
        let view = demo.list(SidebarMode::Sources);
        let path = demo.world.default_profile().dir().join("CLAUDE.md");

        let row = file_row(&view, &path).unwrap();

        assert_eq!(row.path.as_deref(), Some(path.as_path()));
        assert_eq!(row.kind, RowKind::Item);
    }

    #[test]
    fn a_symbolic_link_finds_the_row_of_its_target() {
        let demo = demo();
        let view = demo.list(SidebarMode::Files);
        let links = tempfile::tempdir().unwrap();
        let link = links.path().join("project-claude.md");
        symlink(demo.world.northwind().join("CLAUDE.md"), &link).unwrap();

        let row = file_row(&view, &link).unwrap();

        assert_eq!(
            row.path.as_deref(),
            Some(demo.world.northwind().join("CLAUDE.md").as_path())
        );
    }

    #[test]
    fn a_folder_is_not_a_file_row() {
        let demo = demo();
        let view = demo.list(SidebarMode::Files);
        let folder = view
            .sections
            .iter()
            .flat_map(|section| &section.rows)
            .find(|row| row.kind == RowKind::Folder)
            .and_then(|row| row.path.clone())
            .unwrap();

        let err = file_row(&view, &folder).unwrap_err();

        assert!(
            matches!(&err, AppError::NotFound(m) if *m == format!("No file at {} in this environment", folder.display())),
            "{err:?}"
        );
    }

    #[test]
    fn a_path_the_environment_does_not_list_is_not_found() {
        let demo = demo();
        let view = demo.list(SidebarMode::Files);
        let path = demo.world.root().join("elsewhere/missing.md");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();

        let err = file_row(&view, &path).unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::NotFound);
    }

    fn import_row_only_in_sources(files: &ListView, sources: &ListView) -> ListRow {
        sources
            .sections
            .iter()
            .flat_map(|section| &section.rows)
            .filter(|row| row.kind == RowKind::Import)
            .find(|row| {
                row.path
                    .as_deref()
                    .is_some_and(|path| file_row(files, path).is_err())
            })
            .cloned()
            .expect("the demo has an import Files mode does not list")
    }

    #[test]
    fn a_file_listed_in_files_mode_targets_its_file_row_there() {
        let demo = demo();
        let files = demo.list(SidebarMode::Files);
        let path = demo.world.northwind().join("CLAUDE.md");
        let expected = RowTarget::file(file_row(&files, &path).unwrap());

        let (target, mode) = file_target(
            &files,
            || panic!("Sources are built only when Files mode lacks the file"),
            &path,
        )
        .unwrap();

        assert_eq!(target, expected);
        assert_eq!(mode, SidebarMode::Files);
    }

    #[test]
    fn a_file_only_an_import_names_falls_back_to_sources_mode() {
        let demo = demo();
        let files = demo.list(SidebarMode::Files);
        let sources = demo.list(SidebarMode::Sources);
        let import = import_row_only_in_sources(&files, &sources);
        let path = import.path.clone().unwrap();

        let (target, mode) = file_target(&files, || sources, &path).unwrap();

        assert_eq!(target, RowTarget::import(&import));
        assert_eq!(mode, SidebarMode::Sources);
    }

    #[test]
    fn a_path_neither_mode_lists_is_not_found() {
        let demo = demo();
        let files = demo.list(SidebarMode::Files);
        let sources = demo.list(SidebarMode::Sources);
        let path = demo.world.root().join("elsewhere/missing.md");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();

        let err = file_target(&files, || sources, &path).unwrap_err();

        assert_eq!(err.kind(), crate::error::ErrorKind::NotFound);
    }

    #[test]
    fn no_filter_or_a_blank_one_lists_everything() {
        let demo = demo();
        let sidebar = demo.list(SidebarMode::Sources).sidebar;

        for filter in [None, Some(""), Some("   ")] {
            assert_eq!(
                list_query(SidebarMode::Sources, filter, &sidebar),
                query(SidebarMode::Sources, None, ""),
                "{filter:?}"
            );
        }
    }

    #[test]
    fn a_group_key_or_label_in_any_case_becomes_the_group() {
        let demo = demo();
        let sidebar = demo.list(SidebarMode::Sources).sidebar;
        let plugin = sidebar
            .iter()
            .flat_map(|section| &section.groups)
            .find(|group| group.key.starts_with("plugin:"))
            .unwrap();

        for (filter, key) in [
            ("user", "user"),
            ("USER", "user"),
            ("User", "user"),
            ("user (default)", "user"),
            ("project", "project"),
            (plugin.label.as_str(), plugin.key.as_str()),
            (plugin.key.as_str(), plugin.key.as_str()),
        ] {
            assert_eq!(
                list_query(SidebarMode::Sources, Some(filter), &sidebar),
                query(SidebarMode::Sources, Some(key), ""),
                "{filter}"
            );
        }
    }

    #[test]
    fn in_types_mode_a_type_alias_becomes_the_type_group() {
        let demo = demo();
        let sidebar = demo.list(SidebarMode::Types).sidebar;

        for (filter, key) in [
            ("skill", "skill"),
            ("SKILL", "skill"),
            ("Skills", "skill"),
            ("mcp", "mcp-server"),
            ("Server", "mcp-server"),
            ("subagent", "agent"),
            ("style", "output-style"),
        ] {
            assert_eq!(
                list_query(SidebarMode::Types, Some(filter), &sidebar),
                query(SidebarMode::Types, Some(key), ""),
                "{filter}"
            );
        }
    }

    #[test]
    fn outside_types_mode_an_alias_is_a_search() {
        let demo = demo();
        let sidebar = demo.list(SidebarMode::Sources).sidebar;

        assert_eq!(
            list_query(SidebarMode::Sources, Some("mcp"), &sidebar),
            query(SidebarMode::Sources, None, "mcp")
        );
    }

    #[test]
    fn words_that_name_no_group_are_the_search() {
        let demo = demo();
        let sidebar = demo.list(SidebarMode::Files).sidebar;

        assert_eq!(
            list_query(SidebarMode::Files, Some("  review notes "), &sidebar),
            query(SidebarMode::Files, None, "review notes")
        );
    }

    #[test]
    fn a_files_row_targets_its_own_id_as_the_file_and_keeps_its_other_places() {
        let row = list_row("30", false, places());

        assert_eq!(
            RowTarget::file(&row),
            RowTarget {
                id: "file:/w/home/.claude/notes.md".into(),
                places: Places {
                    file: Some("file:/w/home/.claude/notes.md".into()),
                    ..places()
                },
                every_session: true,
            }
        );
    }

    #[test]
    fn an_import_targets_its_own_id_as_the_item_and_clears_the_file() {
        let row = ListRow {
            id: "import:user/rule/notes:/w/home/.claude/docs/a.md".into(),
            places: Places {
                file: Some("file:/w/home/.claude/docs/a.md".into()),
                ..places()
            },
            ..list_row("10", false, places())
        };

        assert_eq!(
            RowTarget::import(&row),
            RowTarget {
                id: "import:user/rule/notes:/w/home/.claude/docs/a.md".into(),
                places: Places {
                    item: Some("import:user/rule/notes:/w/home/.claude/docs/a.md".into()),
                    file: None,
                    ..places()
                },
                every_session: true,
            }
        );
    }

    #[test]
    fn a_row_loads_every_session_only_with_a_figure_and_not_dimmed() {
        for (figure, dimmed, expected) in
            [("30", false, true), ("", false, false), ("30", true, false)]
        {
            let row = list_row(figure, dimmed, places());
            assert_eq!(
                RowTarget::file(&row).every_session,
                expected,
                "{figure:?} {dimmed}"
            );
            assert_eq!(
                RowTarget::import(&row).every_session,
                expected,
                "{figure:?} {dimmed}"
            );
        }
    }

    #[test]
    fn an_items_target_carries_its_places_and_whether_it_loads_every_session() {
        let demo = demo();
        let environment = demo.environment();
        let item = environment
            .items
            .iter()
            .find(|item| item.loads_every_session())
            .unwrap();
        let shadowed = EnvItem {
            state: ItemState::Shadowed,
            ..item.clone()
        };
        let free = EnvItem {
            cost: Cost {
                every_session: 0,
                when_used: 5,
            },
            ..item.clone()
        };

        let target = RowTarget::item(item);

        assert_eq!(target.id, item.id);
        assert_eq!(target.places.item.as_deref(), Some(item.id.as_str()));
        assert!(target.every_session);
        assert!(!RowTarget::item(&shadowed).every_session);
        assert!(!RowTarget::item(&free).every_session);
    }
}
