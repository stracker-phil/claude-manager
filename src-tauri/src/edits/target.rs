//! What a list row lets the owner edit: an item's file through the item editor, or any other file the
//! environment knows as plain text; and why a row can't be edited (read-only sources, entries inside a JSON file,
//! the real files in a debug build). The writer's policy has the last word when a plan is applied.

use std::path::{Path, PathBuf};

use crate::detail::file::{importer_of, is_known, item_of_file, location_of};
use crate::detail::{DetailContext, import_path, not_found};
use crate::environment::EnvItem;
use crate::error::{AppError, AppResult};
use crate::scan::{Item, ItemType, Source};

/// How a row's file is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    /// Frontmatter fields and a Markdown body (a CLAUDE.md file: the body only).
    Markdown(ItemType),
    /// The whole file as text; `json` files must stay valid JSON.
    Text { json: bool },
}

/// The file a row edits.
pub struct Target<'a> {
    pub path: PathBuf,
    pub kind: EditKind,
    /// The item the file holds, for its cost and title.
    pub item: Option<(&'a Item, &'a EnvItem)>,
}

/// The file the row `id` edits; `read_only` with the reason when it can't be edited, `not_found` for a row the
/// environment doesn't have.
pub fn resolve<'a>(context: &DetailContext<'a>, id: &str) -> AppResult<Target<'a>> {
    if context.paths.read_only() {
        return Err(AppError::ReadOnly(
            "The real Claude Code files are read-only in this build".into(),
        ));
    }
    if let Some(found) = by_item_id(context, id) {
        return item_target(found);
    }
    if let Some(path) = id.strip_prefix("file:").map(PathBuf::from) {
        // A file whose one item is an entry (a lone hook or MCP server) is edited as the whole file.
        if let Some(found) = item_of_file(context, &path)
            && (!is_entry(found.0) || found.0.read_only)
        {
            return item_target(found);
        }
        return file_target(context, id, path);
    }
    if id.starts_with("folder:") {
        return Err(no_text());
    }
    if let Some(path) = import_path(id) {
        return import_target(context, id, path);
    }
    Err(not_found(id))
}

fn by_item_id<'a>(context: &DetailContext<'a>, id: &str) -> Option<(&'a Item, &'a EnvItem)> {
    let scanned = context.scan.items.iter().find(|item| item.id == id)?;
    let listed = context
        .environment
        .items
        .iter()
        .find(|item| item.id == id)?;
    Some((scanned, listed))
}

fn item_target<'a>((item, listed): (&'a Item, &'a EnvItem)) -> AppResult<Target<'a>> {
    if item.read_only {
        return Err(AppError::ReadOnly(read_only_reason(&item.source)));
    }
    let path = item
        .path
        .clone()
        .ok_or_else(|| AppError::ReadOnly("It has no file to edit".into()))?;
    if is_entry(item) {
        return Err(AppError::ReadOnly(format!(
            "It's an entry in {}; edit that file in Files mode",
            file_name(&path)
        )));
    }
    let kind = match item.item_type {
        ItemType::Settings => EditKind::Text { json: true },
        markdown => EditKind::Markdown(markdown),
    };
    Ok(Target {
        path,
        kind,
        item: Some((item, listed)),
    })
}

fn file_target<'a>(context: &DetailContext<'a>, id: &str, path: PathBuf) -> AppResult<Target<'a>> {
    if !is_known(context, &path) {
        return Err(not_found(id));
    }
    if path.is_dir() {
        return Err(no_text());
    }
    if let Some(location) = location_of(context, &path)
        && location.is_read_only()
    {
        return Err(AppError::ReadOnly(format!(
            "{} files are read-only",
            location.label
        )));
    }
    if let Some(importer) = importer_of(context, &path)
        && importer.read_only
    {
        return Err(AppError::ReadOnly(read_only_reason(&importer.source)));
    }
    Ok(plain(path))
}

fn import_target<'a>(
    context: &DetailContext<'a>,
    id: &str,
    path: PathBuf,
) -> AppResult<Target<'a>> {
    let importer = importer_of(context, &path).ok_or_else(|| not_found(id))?;
    if importer.read_only {
        return Err(AppError::ReadOnly(read_only_reason(&importer.source)));
    }
    Ok(plain(path))
}

fn plain<'a>(path: PathBuf) -> Target<'a> {
    let json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    Target {
        path,
        kind: EditKind::Text { json },
        item: None,
    }
}

/// An entry inside a JSON file rather than a file of its own.
fn is_entry(item: &Item) -> bool {
    matches!(item.item_type, ItemType::Hook | ItemType::McpServer)
}

fn no_text() -> AppError {
    AppError::ReadOnly("A folder has no text to edit".into())
}

/// Why the app never writes an item of `source`.
pub(crate) fn read_only_reason(source: &Source) -> String {
    match source {
        Source::Managed => "Managed by your organization; read-only".into(),
        Source::Synced => "Synced from your claude.ai account; read-only".into(),
        Source::Plugin { .. } => format!("Comes with the {} plugin; read-only", source.label()),
        Source::Connectors => "Known only to `claude mcp list`; read-only".into(),
        _ => "Read-only".into(),
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{self, Cost};
    use crate::environment::selection::Selection;
    use crate::environment::session::EnvironmentState;
    use crate::environment::{Environment, ItemState, ProfileInfo};
    use crate::error::ErrorKind;
    use crate::list::file_id;
    use crate::scan::Scan;
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    const CORE: u32 = 16_000;
    const MARKDOWN_SKILL: EditKind = EditKind::Markdown(ItemType::Skill);
    const PLAIN: EditKind = EditKind::Text { json: false };
    const JSON: EditKind = EditKind::Text { json: true };

    #[derive(Clone, Copy)]
    enum Project {
        None,
        Northwind,
        Acme,
    }

    struct Demo {
        _dir: tempfile::TempDir,
        world: DemoWorld,
        state: EnvironmentState,
    }

    fn demo(project: Project) -> Demo {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let project = match project {
            Project::None => None,
            Project::Northwind => Some(world.northwind()),
            Project::Acme => Some(world.acme()),
        };
        let state = listed_environment(
            world.paths(),
            Selection {
                profile: world.default_profile().dir().to_path_buf(),
                project,
            },
        );
        Demo {
            _dir: dir,
            world,
            state,
        }
    }

    /// What `resolve` found for a row: the file, how it is edited and whether it holds an item.
    type Resolved = AppResult<(PathBuf, EditKind, bool)>;

    impl Demo {
        fn with<R>(&self, paths: &ClaudePaths, view: impl FnOnce(&DetailContext) -> R) -> R {
            self.state
                .with_scan(self.world.paths(), CORE, |environment, scan, selection| {
                    view(&DetailContext {
                        paths,
                        selection,
                        environment: &environment,
                        scan,
                    })
                })
        }

        fn find(&self, pick: impl Fn(&EnvItem) -> bool) -> String {
            self.with(self.world.paths(), |context| {
                context
                    .environment
                    .items
                    .iter()
                    .find(|item| pick(item))
                    .map(|item| item.id.clone())
                    .expect("a matching item")
            })
        }

        fn resolved_with(&self, paths: &ClaudePaths, id: &str) -> Resolved {
            self.with(paths, |context| {
                resolve(context, id).map(|target| (target.path, target.kind, target.item.is_some()))
            })
        }

        fn resolved(&self, id: &str) -> Resolved {
            self.resolved_with(self.world.paths(), id)
        }

        fn kind(&self, id: &str) -> EditKind {
            self.resolved(id).unwrap_or_else(|e| panic!("{id}: {e}")).1
        }
    }

    fn is(source: Source, item_type: ItemType, slug: &'static str) -> impl Fn(&EnvItem) -> bool {
        move |item| item.source == source && item.item_type == item_type && item.slug == slug
    }

    fn read_only(message: &str) -> AppError {
        AppError::ReadOnly(message.into())
    }

    /// What `resolve` makes of a lone `item`, asked by its id or, with `by_file`, by its file's row.
    fn resolve_in_hand(item: Item, by_file: bool) -> AppResult<EditKind> {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items: vec![EnvItem::new(
                &item,
                Cost {
                    every_session: 0,
                    when_used: 0,
                },
                ItemState::Active,
                None,
            )],
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &crate::cost::Budget::from(0)),
        };
        let selection = Selection {
            profile: paths.default_profile().dir().to_path_buf(),
            project: None,
        };
        let id = match (&item.path, by_file) {
            (Some(path), true) => file_id(path),
            _ => item.id.clone(),
        };
        let scan = Scan {
            items: vec![item],
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        };
        let context = DetailContext {
            paths: &paths,
            selection: &selection,
            environment: &environment,
            scan: &scan,
        };
        resolve(&context, &id).map(|target| target.kind)
    }

    #[test]
    fn an_item_of_the_profile_is_edited_by_its_type() {
        let demo = demo(Project::None);

        for (item_type, slug, expected) in [
            (ItemType::Skill, "release-notes", MARKDOWN_SKILL),
            (ItemType::Skill, "sql-helper", MARKDOWN_SKILL),
            (
                ItemType::Agent,
                "code-reviewer",
                EditKind::Markdown(ItemType::Agent),
            ),
            (
                ItemType::Rule,
                "typescript.md",
                EditKind::Markdown(ItemType::Rule),
            ),
            (
                ItemType::Command,
                "standup",
                EditKind::Markdown(ItemType::Command),
            ),
            (
                ItemType::OutputStyle,
                "concise",
                EditKind::Markdown(ItemType::OutputStyle),
            ),
            (
                ItemType::ClaudeMd,
                "CLAUDE.md",
                EditKind::Markdown(ItemType::ClaudeMd),
            ),
            (ItemType::Settings, "settings.json", JSON),
        ] {
            let id = demo.find(is(Source::User, item_type, slug));

            let (_, kind, has_item) = demo.resolved(&id).unwrap();

            assert_eq!(kind, expected, "{slug}");
            assert!(has_item, "{slug}");
        }
    }

    #[test]
    fn an_item_edits_the_file_it_lives_in() {
        let demo = demo(Project::None);
        let id = demo.find(is(Source::User, ItemType::Skill, "release-notes"));

        let (path, _, _) = demo.resolved(&id).unwrap();

        assert_eq!(
            path,
            demo.world
                .default_profile()
                .skills_dir()
                .join("release-notes/SKILL.md")
        );
    }

    #[test]
    fn memory_notes_are_edited_as_markdown_with_frontmatter() {
        let demo = demo(Project::Northwind);

        for slug in ["test-database.md", "MEMORY.md"] {
            let id = demo.find(is(Source::Memory, ItemType::MemoryNote, slug));

            assert_eq!(
                demo.kind(&id),
                EditKind::Markdown(ItemType::MemoryNote),
                "{slug}"
            );
        }
    }

    #[test]
    fn items_of_managed_plugin_and_connector_sources_are_read_only_with_their_reason() {
        let demo = demo(Project::None);
        let cases: [(fn(&EnvItem) -> bool, &str); 5] = [
            (
                |item| item.source == Source::Managed && item.item_type == ItemType::Settings,
                "Managed by your organization; read-only",
            ),
            (
                |item| item.source == Source::Managed && item.item_type == ItemType::ClaudeMd,
                "Managed by your organization; read-only",
            ),
            (
                |item| {
                    matches!(item.source, Source::Plugin { .. })
                        && item.item_type == ItemType::Skill
                },
                "Comes with the review-kit plugin; read-only",
            ),
            (
                |item| {
                    matches!(item.source, Source::Plugin { .. })
                        && item.item_type == ItemType::Agent
                },
                "Comes with the review-kit plugin; read-only",
            ),
            (
                |item| item.source == Source::Connectors,
                "Known only to `claude mcp list`; read-only",
            ),
        ];

        for (pick, message) in cases {
            let id = demo.find(pick);

            assert_eq!(demo.resolved(&id).err(), Some(read_only(message)), "{id}");
        }
    }

    #[test]
    fn a_synced_item_is_read_only_and_an_item_without_a_file_has_nothing_to_edit() {
        let synced = Item {
            path: Some(PathBuf::from("/w/home/.claude/skills/shared/SKILL.md")),
            ..Item::new(
                Source::Synced,
                ItemType::Skill,
                "shared",
                "shared".into(),
                "Shared".into(),
            )
        };
        let without_file = Item::new(
            Source::User,
            ItemType::Skill,
            "floating",
            "floating".into(),
            "Floating".into(),
        );
        let ordinary = Item {
            path: Some(PathBuf::from("/w/home/.claude/skills/own/SKILL.md")),
            ..Item::new(
                Source::User,
                ItemType::Skill,
                "own",
                "own".into(),
                "Own".into(),
            )
        };

        assert_eq!(
            resolve_in_hand(synced, false),
            Err(read_only("Synced from your claude.ai account; read-only"))
        );
        assert_eq!(
            resolve_in_hand(without_file, false),
            Err(read_only("It has no file to edit"))
        );
        assert_eq!(resolve_in_hand(ordinary, false), Ok(MARKDOWN_SKILL));
    }

    #[test]
    fn the_file_row_of_a_lone_mcp_server_is_edited_as_json_text() {
        let demo = demo(Project::Northwind);
        let file = demo.world.northwind().join(".mcp.json");

        let resolved = demo.resolved(&file_id(&file)).unwrap();

        assert_eq!(resolved, (file, JSON, false));
    }

    #[test]
    fn the_file_row_of_a_lone_read_only_entry_keeps_its_read_only_reason() {
        let entry = Item {
            path: Some(PathBuf::from("/w/plugin/.mcp.json")),
            ..Item::new(
                Source::Plugin {
                    id: "review-kit@example-tools".into(),
                },
                ItemType::McpServer,
                "k",
                "docs".into(),
                "docs".into(),
            )
        };

        assert_eq!(
            resolve_in_hand(entry, true),
            Err(read_only("Comes with the review-kit plugin; read-only"))
        );
    }

    #[test]
    fn a_folder_has_no_text_to_edit() {
        let demo = demo(Project::None);
        let folder = demo
            .world
            .default_profile()
            .skills_dir()
            .join("release-notes");

        for id in [file_id(&folder), format!("folder:{}", folder.display())] {
            assert_eq!(
                demo.resolved(&id).err(),
                Some(read_only("A folder has no text to edit")),
                "{id}"
            );
        }
    }

    #[test]
    fn hooks_and_mcp_servers_are_entries_of_a_json_file_edited_there() {
        let demo = demo(Project::Northwind);

        let hook = demo.find(is(Source::User, ItemType::Hook, "PostToolUse"));
        let server = demo.find(is(Source::Project, ItemType::McpServer, "notes-index"));

        assert_eq!(
            demo.resolved(&hook).err(),
            Some(read_only(
                "It's an entry in settings.json; edit that file in Files mode"
            ))
        );
        assert_eq!(
            demo.resolved(&server).err(),
            Some(read_only(
                "It's an entry in .mcp.json; edit that file in Files mode"
            ))
        );
    }

    #[test]
    fn the_file_row_of_an_item_edits_the_item() {
        let demo = demo(Project::None);
        let skill = demo
            .world
            .default_profile()
            .skills_dir()
            .join("release-notes/SKILL.md");
        let settings = demo.world.default_profile().dir().join("settings.json");

        let skill_row = demo.resolved(&file_id(&skill)).unwrap();
        let settings_row = demo.resolved(&file_id(&settings)).unwrap();

        assert_eq!(skill_row, (skill, MARKDOWN_SKILL, true));
        assert_eq!(settings_row, (settings, JSON, true));
    }

    #[test]
    fn a_file_the_environment_knows_but_no_item_owns_is_edited_as_text() {
        let demo = demo(Project::None);
        let profile = demo.world.default_profile();
        let files = [
            (profile.dir().join("notes/writing-style.md"), PLAIN),
            (
                profile.skills_dir().join("release-notes/template.md"),
                PLAIN,
            ),
            (
                profile
                    .skills_dir()
                    .join("release-notes/scripts/collect.sh"),
                PLAIN,
            ),
        ];

        for (path, expected) in files {
            let resolved = demo.resolved(&file_id(&path)).unwrap();

            assert_eq!(
                resolved,
                (path.clone(), expected, false),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn a_json_file_with_several_items_is_edited_as_json_text() {
        let demo = demo(Project::Acme);
        let file = demo.world.acme().join(".mcp.json");

        let resolved = demo.resolved(&file_id(&file)).unwrap();

        assert_eq!(resolved, (file, JSON, false));
    }

    #[test]
    fn a_file_imported_by_a_claude_md_is_edited_as_text_through_its_import_row() {
        let demo = demo(Project::None);
        let claude_md = demo.find(is(Source::User, ItemType::ClaudeMd, "CLAUDE.md"));
        let style = demo
            .world
            .default_profile()
            .dir()
            .join("notes/writing-style.md");

        let resolved = demo
            .resolved(&format!("import:{claude_md}:{}", style.display()))
            .unwrap();

        assert_eq!(resolved, (style, PLAIN, false));
    }

    #[test]
    fn rows_the_environment_does_not_have_are_not_found() {
        let demo = demo(Project::None);
        let claude_md = demo.find(is(Source::User, ItemType::ClaudeMd, "CLAUDE.md"));
        let ids = [
            "user/skill/nothing".to_string(),
            file_id(Path::new("/nowhere/notes.md")),
            format!("import:{claude_md}:/nowhere/notes.md"),
        ];

        for id in ids {
            assert_eq!(
                demo.resolved(&id).err().map(|e| e.kind()),
                Some(ErrorKind::NotFound),
                "{id}"
            );
        }
    }

    #[test]
    fn the_real_claude_files_are_read_only_for_every_row() {
        let demo = demo(Project::None);
        let real = ClaudePaths::for_build(Path::new("/unused"), demo.world.paths().home(), true);
        let skill = demo.find(is(Source::User, ItemType::Skill, "release-notes"));
        let file = file_id(
            &demo
                .world
                .default_profile()
                .dir()
                .join("notes/writing-style.md"),
        );

        for id in [skill, file, "user/skill/nothing".to_string()] {
            assert_eq!(
                demo.resolved_with(&real, &id).err(),
                Some(read_only(
                    "The real Claude Code files are read-only in this build"
                )),
                "{id}"
            );
        }
    }
}
