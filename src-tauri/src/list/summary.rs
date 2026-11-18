//! The status bar's line about the selection (ADR 0038): what the shown row, or else the sidebar's page or group,
//! costs, in the words the list and the detail use. Pure, like `build`.

use std::path::Path;

use super::files::Location;
use super::filter::Filter;
use super::rows::{RowContext, file_name, nested_imports, path_cost};
use super::states::{import_problem, state_reason};
use super::{ListQuery, sidebar};
use crate::cost::{self, ContentKind, compact};
use crate::environment::{EnvItem, Environment};
use crate::scan::Scan;
use crate::store::ui::{SidebarMode, SidebarSelection};

/// What the selection costs: the row `row` when one is shown, else the sidebar's page or group. `locations` reads
/// the locations' files, only when the summary needs them.
pub fn selection_summary(
    environment: &Environment,
    scan: &Scan,
    locations: impl FnOnce() -> Vec<Location>,
    query: &ListQuery,
    sidebar: &SidebarSelection,
    row: Option<&str>,
) -> String {
    let locations = if needs_locations(query, row) {
        locations()
    } else {
        Vec::new()
    };
    let locations = locations.as_slice();
    let context = RowContext::new(environment, scan);
    if let Some(text) = row.and_then(|id| row_summary(&context, scan, locations, id)) {
        return text;
    }
    match sidebar {
        SidebarSelection::Environment => environment_summary("Environment", environment),
        SidebarSelection::SessionPreview => environment_summary("Sessions", environment),
        SidebarSelection::All => {
            scope_summary(&context, locations, query, sidebar::ALL_KEY).unwrap_or_default()
        }
        SidebarSelection::Group { key } => {
            scope_summary(&context, locations, query, key).unwrap_or_default()
        }
    }
}

/// Whether the summary needs the locations' files (Files mode, a file's or folder's row).
fn needs_locations(query: &ListQuery, row: Option<&str>) -> bool {
    query.mode == SidebarMode::Files
        || row.is_some_and(|id| id.starts_with("file:") || id.starts_with("folder:"))
}

fn tokens(count: u32) -> String {
    format!("{} tokens", compact(count))
}

/// `Environment · 17k tokens every session, incl. 9k for Claude Code itself`.
fn environment_summary(title: &str, environment: &Environment) -> String {
    let totals = &environment.totals;
    format!(
        "{title} · {} every session, incl. {} for Claude Code itself",
        tokens(totals.every_session),
        compact(totals.core)
    )
}

/// `Project · 5.3k tokens every session · 16 items`, with the sidebar's count for the search and the filter; `key`
/// may be the All row's.
fn scope_summary(
    context: &RowContext,
    locations: &[Location],
    query: &ListQuery,
    key: &str,
) -> Option<String> {
    let filter = Filter::new(query);
    let (sections, things) = match query.mode {
        SidebarMode::Files => (
            sidebar::location_groups(context, locations, &filter, false),
            "file",
        ),
        mode => (
            sidebar::item_groups(
                context.environment,
                mode,
                &filter,
                query.group.as_deref(),
                false,
            ),
            "item",
        ),
    };
    let all = sidebar::all_group(query.mode, &sections, false);
    let group = std::iter::once(&all)
        .chain(sections.iter().flat_map(|section| &section.groups))
        .find(|group| group.key == key)?;
    let count = format!(
        "{} {things}{}",
        group.count,
        if group.count == 1 { "" } else { "s" }
    );
    Some(if group.tokens > 0 {
        format!(
            "{} · {} every session · {count}",
            group.label,
            tokens(group.tokens)
        )
    } else {
        format!("{} · {count}", group.label)
    })
}

fn row_summary(
    context: &RowContext,
    scan: &Scan,
    locations: &[Location],
    id: &str,
) -> Option<String> {
    let environment = context.environment;
    if let Some(item) = environment.items.iter().find(|item| item.id == id) {
        return Some(item_summary(environment, scan, item));
    }
    if let Some(path) = id.strip_prefix("file:") {
        return Some(file_summary(context, locations, Path::new(path)));
    }
    if let Some(path) = id.strip_prefix("folder:") {
        return Some(folder_summary(locations, Path::new(path)));
    }
    id.starts_with("import:")
        .then(|| import_summary(environment, scan, id))
        .flatten()
}

/// `Code reviewer · 29 tokens every session · +53 in its own context`, `CLAUDE.md · 1.4k tokens (+3.4k imported)
/// · every session`, or why it doesn't load.
fn item_summary(environment: &Environment, scan: &Scan, item: &EnvItem) -> String {
    let name = &item.name;
    let winner = item
        .shadowed_by
        .as_deref()
        .and_then(|id| environment.items.iter().find(|other| other.id == id));
    if let Some(reason) = state_reason(item, winner) {
        return format!("{name} · {reason}");
    }
    let (every_session, when_used) = (item.cost.every_session, item.cost.when_used);
    let imported = scan
        .items
        .iter()
        .find(|scanned| scanned.id == item.id)
        .map_or(0, |scanned| cost::imports_tokens(&scanned.imports));
    if imported > 0 {
        // A context file loads on one side only, its imports with it.
        let (total, side) = if every_session > 0 {
            (every_session, "every session")
        } else {
            (when_used, "when used")
        };
        return format!(
            "{name} · {} (+{} imported) · {side}",
            tokens(total.saturating_sub(imported)),
            compact(imported)
        );
    }
    let used = cost::when_used_words(item.item_type);
    match (every_session, when_used) {
        (0, 0) => format!("{name} · not loaded into context"),
        (every, 0) => format!("{name} · {} every session", tokens(every)),
        (0, when) => format!("{name} · {} {used}", tokens(when)),
        (every, when) => format!(
            "{name} · {} every session · +{} {used}",
            tokens(every),
            compact(when)
        ),
    }
}

/// `report.md · 120 tokens · imported by CLAUDE.md`: its own text, and the file that imports it.
fn import_summary(environment: &Environment, scan: &Scan, id: &str) -> Option<String> {
    for item in &environment.items {
        let Some(scanned) = scan.items.iter().find(|scanned| scanned.id == item.id) else {
            continue;
        };
        let nested = nested_imports(&item.id, &scanned.imports);
        let Some(index) = nested.iter().position(|entry| entry.row_id == id) else {
            continue;
        };
        let entry = &nested[index];
        let parent = nested[..index]
            .iter()
            .rev()
            .find(|earlier| earlier.depth + 1 == entry.depth)
            .map_or_else(
                || item.name.clone(),
                |earlier| file_name(&earlier.import.path),
            );
        let import = entry.import;
        let what = import_problem(import.state)
            .unwrap_or_else(|| tokens(cost::estimate(&import.text, ContentKind::Prose)));
        return Some(format!(
            "{} · {what} · imported by {parent}",
            file_name(&import.path)
        ));
    }
    None
}

/// The location that holds `path`: the first listing it or a file below it, else the deepest root above it (the
/// first of equals: Project and Project (Only You) share the project's root).
fn location_of<'a>(locations: &'a [Location], path: &Path) -> Option<&'a Location> {
    locations
        .iter()
        .find(|location| location.files.iter().any(|file| file.starts_with(path)))
        .or_else(|| {
            locations
                .iter()
                .rev()
                .filter(|location| path.starts_with(&location.root))
                .max_by_key(|location| location.root.components().count())
        })
}

/// `settings.json · User`, with what its items cost when they load something.
fn file_summary(context: &RowContext, locations: &[Location], path: &Path) -> String {
    let mut parts = vec![file_name(path)];
    parts.extend(location_of(locations, path).map(|location| location.label.clone()));
    let (every_session, when_used) = path_cost(context, path);
    if every_session > 0 {
        parts.push(format!("{} every session", tokens(every_session)));
    }
    if when_used > 0 {
        let used =
            cost::file_when_used_words(context.items_in(path).iter().map(|item| item.item_type));
        parts.push(format!("+{} {used}", compact(when_used)));
    }
    parts.join(" · ")
}

/// `skills · User · 4 files`.
fn folder_summary(locations: &[Location], path: &Path) -> String {
    let mut parts = vec![file_name(path)];
    if let Some(location) = location_of(locations, path) {
        let files = location
            .files
            .iter()
            .filter(|file| file.starts_with(path))
            .count();
        parts.push(location.label.clone());
        parts.push(format!("{files} file{}", if files == 1 { "" } else { "s" }));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::Cost;
    use crate::environment::{ItemState, ProfileInfo, ProjectInfo};
    use crate::list::{Icon, import_row_id};
    use crate::scan::{Import, ImportState, Item, ItemType, Source};

    const PROJECT: &str = "/w/home/projects/app";

    const USER_MD: &str = "user/claude-md/CLAUDE.md";
    const RULE: &str = "user/rule/commit-messages";
    const USER_SKILL: &str = "user/skill/release-notes";
    const COMMAND: &str = "user/command/standup";
    const PLANNER: &str = "user/agent/planner";
    const STOP_HOOK: &str = "user/hook/Stop";
    const USER_SETTINGS: &str = "user/settings/settings.json";
    const PROJECT_SKILL: &str = "project/skill/release-notes";
    const SERVER: &str = "project/mcp-server/acme-db";
    const NESTED_MD: &str = "project/claude-md/packages-api";
    const LOCAL_SETTINGS: &str = "project-local/settings/settings.local.json";
    const AUDITOR: &str = "plugin:review-kit@example-tools/agent/review-kit:security-auditor";
    const AUDITOR_FILE: &str = "/w/plugins/review-kit/agents/security-auditor.md";

    type Spec = (Item, Cost, ItemState, Option<&'static str>);

    struct Demo {
        environment: Environment,
        scan: Scan,
        locations: Vec<Location>,
    }

    fn item(
        source: Source,
        item_type: ItemType,
        key: &str,
        name: &str,
        path: Option<&str>,
    ) -> Item {
        Item {
            path: path.map(PathBuf::from),
            ..Item::new(source, item_type, key, key.into(), name.into())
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

    fn active(item: Item, every_session: u32, when_used: u32) -> Spec {
        spec(item, every_session, when_used, ItemState::Active)
    }

    fn import(reference: &str, state: ImportState, chars: usize, imports: Vec<Import>) -> Import {
        Import {
            reference: reference.into(),
            path: import_path(reference),
            state,
            text: "x".repeat(chars),
            imports,
        }
    }

    fn import_path(reference: &str) -> PathBuf {
        PathBuf::from(format!("/w/home/.claude/{reference}"))
    }

    fn location(key: &str, label: &str, icon: Icon, root: &str, files: &[&str]) -> Location {
        Location {
            key: key.into(),
            label: label.into(),
            icon,
            root: PathBuf::from(root),
            display_root: root.into(),
            files: files.iter().map(PathBuf::from).collect(),
            home: PathBuf::from("/w/home"),
            sizes: Default::default(),
        }
    }

    /// Imports of 360, 72, 36 and 36 characters cost 100, 20, 10 and 10 tokens.
    fn demo() -> Demo {
        let user_md = Item {
            imports: vec![
                import(
                    "docs/glossary.md",
                    ImportState::Loaded,
                    360,
                    vec![
                        import("docs/terms.md", ImportState::Loaded, 72, vec![]),
                        import("docs/missing.md", ImportState::Missing, 0, vec![]),
                    ],
                ),
                import("docs/locked.md", ImportState::Unreadable, 0, vec![]),
            ],
            ..item(
                Source::User,
                ItemType::ClaudeMd,
                "CLAUDE.md",
                "CLAUDE.md",
                Some("/w/home/.claude/CLAUDE.md"),
            )
        };
        let nested_md = Item {
            imports: vec![import("docs/api.md", ImportState::Loaded, 36, vec![])],
            ..item(
                Source::Project,
                ItemType::ClaudeMd,
                "packages-api",
                "CLAUDE.md",
                Some("/w/home/projects/app/packages/api/CLAUDE.md"),
            )
        };
        let user = |item_type, key: &str, name: &str, path: Option<&str>| {
            item(Source::User, item_type, key, name, path)
        };
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let specs: Vec<Spec> = vec![
            active(user_md, 1_420, 0),
            active(
                user(
                    ItemType::Rule,
                    "commit-messages",
                    "Commit messages",
                    Some("/w/home/.claude/rules/commit-messages.md"),
                ),
                120,
                0,
            ),
            shadowed(
                spec(
                    user(
                        ItemType::Skill,
                        "release-notes",
                        "Release notes",
                        Some("/w/home/.claude/skills/release-notes/SKILL.md"),
                    ),
                    30,
                    900,
                    ItemState::Shadowed,
                ),
                PROJECT_SKILL,
            ),
            active(user(ItemType::Command, "standup", "Standup", None), 0, 500),
            active(user(ItemType::Agent, "planner", "Planner", None), 0, 400),
            active(
                user(
                    ItemType::Hook,
                    "Stop",
                    "Stop",
                    Some("/w/home/.claude/settings.json"),
                ),
                0,
                0,
            ),
            active(
                user(
                    ItemType::Settings,
                    "settings.json",
                    "settings.json",
                    Some("/w/home/.claude/settings.json"),
                ),
                0,
                0,
            ),
            active(
                item(
                    Source::Project,
                    ItemType::Skill,
                    "release-notes",
                    "Release notes",
                    Some("/w/home/projects/app/.claude/skills/release-notes/SKILL.md"),
                ),
                30,
                1_200,
            ),
            spec(
                item(
                    Source::Project,
                    ItemType::McpServer,
                    "acme-db",
                    "acme-db",
                    None,
                ),
                80,
                0,
                ItemState::NeedsApproval,
            ),
            active(nested_md, 0, 310),
            active(
                item(
                    Source::ProjectLocal,
                    ItemType::Settings,
                    "settings.local.json",
                    "settings.local.json",
                    Some("/w/home/projects/app/.claude/settings.local.json"),
                ),
                0,
                0,
            ),
            active(
                item(
                    plugin,
                    ItemType::Agent,
                    "review-kit:security-auditor",
                    "Security auditor",
                    Some(AUDITOR_FILE),
                ),
                25,
                600,
            ),
        ];
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: Some(ProjectInfo::new(&paths, Path::new(PROJECT))),
            items: specs
                .iter()
                .map(|(item, cost, state, by)| {
                    EnvItem::new(item, *cost, *state, (*by).map(String::from))
                })
                .collect(),
            problems: Vec::new(),
            totals: cost::totals(
                [
                    (ItemType::ClaudeMd, Cost::every_session(1_420)),
                    (ItemType::Rule, Cost::every_session(120)),
                ],
                9_000,
            ),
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
        let locations = vec![
            location(
                "user",
                "User",
                Icon::User,
                "/w/home/.claude",
                &[
                    "/w/home/.claude/CLAUDE.md",
                    "/w/home/.claude/notes.txt",
                    "/w/home/.claude/settings.json",
                    "/w/home/.claude/rules/commit-messages.md",
                    "/w/home/.claude/skills/release-notes/SKILL.md",
                    "/w/home/.claude/skills/release-notes/scripts/collect.sh",
                ],
            ),
            location(
                "project",
                "Project",
                Icon::Project,
                PROJECT,
                &[
                    "/w/home/projects/app/.claude/skills/release-notes/SKILL.md",
                    "/w/home/projects/app/packages/api/CLAUDE.md",
                ],
            ),
            location(
                "project-local",
                "Project (Only You)",
                Icon::ProjectLocal,
                PROJECT,
                &["/w/home/projects/app/.claude/settings.local.json"],
            ),
            location(
                "plugin:review-kit@example-tools",
                "review-kit",
                Icon::Plugin,
                "/w/plugins/review-kit",
                &[AUDITOR_FILE],
            ),
        ];
        Demo {
            environment,
            scan,
            locations,
        }
    }

    fn query(mode: SidebarMode) -> ListQuery {
        ListQuery {
            mode,
            ..ListQuery::default()
        }
    }

    fn group(key: &str) -> SidebarSelection {
        SidebarSelection::Group { key: key.into() }
    }

    fn summarize(query: &ListQuery, sidebar: &SidebarSelection, row: Option<&str>) -> String {
        let demo = demo();
        selection_summary(
            &demo.environment,
            &demo.scan,
            || demo.locations,
            query,
            sidebar,
            row,
        )
    }

    fn row_text(row: &str) -> String {
        summarize(
            &query(SidebarMode::Sources),
            &SidebarSelection::Environment,
            Some(row),
        )
    }

    fn group_text(query: &ListQuery, key: &str) -> String {
        summarize(query, &group(key), None)
    }

    fn glossary_row() -> String {
        import_row_id(USER_MD, &import_path("docs/glossary.md"))
    }

    #[test]
    fn an_agent_says_what_it_costs_every_session_and_in_its_own_context() {
        assert_eq!(
            row_text(AUDITOR),
            "Security auditor · 25 tokens every session · +600 in its own context"
        );
    }

    #[test]
    fn an_agent_with_only_a_prompt_says_its_own_context() {
        assert_eq!(row_text(PLANNER), "Planner · 400 tokens in its own context");
    }

    #[test]
    fn a_skill_says_what_it_costs_every_session_and_when_used() {
        assert_eq!(
            row_text(PROJECT_SKILL),
            "Release notes · 30 tokens every session · +1.2k when used"
        );
    }

    #[test]
    fn a_command_that_costs_only_when_used_says_so() {
        assert_eq!(row_text(COMMAND), "Standup · 500 tokens when used");
    }

    #[test]
    fn an_item_that_costs_only_every_session_says_so() {
        assert_eq!(row_text(RULE), "Commit messages · 120 tokens every session");
    }

    #[test]
    fn hooks_and_settings_files_are_not_loaded_into_context() {
        for (id, name) in [
            (STOP_HOOK, "Stop"),
            (USER_SETTINGS, "settings.json"),
            (LOCAL_SETTINGS, "settings.local.json"),
        ] {
            assert_eq!(
                row_text(id),
                format!("{name} · not loaded into context"),
                "{id}"
            );
        }
    }

    #[test]
    fn a_shadowed_or_unapproved_item_says_why_it_does_not_load() {
        assert_eq!(
            row_text(USER_SKILL),
            "Release notes · Shadowed by Release notes (Project)"
        );
        assert_eq!(
            row_text(SERVER),
            "acme-db · Waiting for approval in Claude Code"
        );
    }

    #[test]
    fn a_context_file_with_loaded_imports_splits_its_own_text_from_the_imported() {
        assert_eq!(
            row_text(USER_MD),
            "CLAUDE.md · 1.3k tokens (+120 imported) · every session"
        );
    }

    #[test]
    fn a_nested_project_claude_md_with_imports_loads_when_used() {
        assert_eq!(
            row_text(NESTED_MD),
            "CLAUDE.md · 300 tokens (+10 imported) · when used"
        );
    }

    #[test]
    fn an_import_row_names_its_tokens_and_the_file_that_imports_it() {
        assert_eq!(
            row_text(&glossary_row()),
            "glossary.md · 100 tokens · imported by CLAUDE.md"
        );
        assert_eq!(
            row_text(&import_row_id(NESTED_MD, &import_path("docs/api.md"))),
            "api.md · 10 tokens · imported by CLAUDE.md"
        );
    }

    #[test]
    fn a_nested_import_names_the_importing_file_not_the_item() {
        let terms = import_row_id(&glossary_row(), &import_path("docs/terms.md"));

        assert_eq!(
            row_text(&terms),
            "terms.md · 20 tokens · imported by glossary.md"
        );
    }

    #[test]
    fn an_import_that_does_not_load_shows_its_problem() {
        let missing = import_row_id(&glossary_row(), &import_path("docs/missing.md"));
        let locked = import_row_id(USER_MD, &import_path("docs/locked.md"));

        assert_eq!(
            row_text(&missing),
            "missing.md · Missing · imported by glossary.md"
        );
        assert_eq!(
            row_text(&locked),
            "locked.md · Can't read it · imported by CLAUDE.md"
        );
    }

    #[test]
    fn a_file_row_names_its_location_and_what_its_items_cost() {
        for (path, expected) in [
            (
                "/w/home/.claude/CLAUDE.md",
                "CLAUDE.md · User · 1.4k tokens every session",
            ),
            (
                "/w/home/.claude/rules/commit-messages.md",
                "commit-messages.md · User · 120 tokens every session",
            ),
            (
                "/w/home/projects/app/.claude/skills/release-notes/SKILL.md",
                "SKILL.md · Project · 30 tokens every session · +1.2k when used",
            ),
            (
                "/w/home/projects/app/packages/api/CLAUDE.md",
                "CLAUDE.md · Project · +310 when used",
            ),
        ] {
            assert_eq!(row_text(&format!("file:{path}")), expected, "{path}");
        }
    }

    #[test]
    fn a_file_whose_items_do_not_load_shows_name_and_location_only() {
        for (path, expected) in [
            ("/w/home/.claude/notes.txt", "notes.txt · User"),
            ("/w/home/.claude/settings.json", "settings.json · User"),
            (
                "/w/home/.claude/skills/release-notes/SKILL.md",
                "SKILL.md · User",
            ),
            (
                "/w/home/projects/app/.claude/settings.local.json",
                "settings.local.json · Project (Only You)",
            ),
        ] {
            assert_eq!(row_text(&format!("file:{path}")), expected, "{path}");
        }
    }

    #[test]
    fn an_unlisted_file_takes_the_location_above_it_and_one_outside_has_only_its_name() {
        assert_eq!(
            row_text("file:/w/home/.claude/extra.txt"),
            "extra.txt · User"
        );
        assert_eq!(row_text("file:/w/elsewhere/orphan.txt"), "orphan.txt");
    }

    #[test]
    fn an_unlisted_file_under_the_project_root_belongs_to_project_not_project_only_you() {
        assert_eq!(
            row_text("file:/w/home/projects/app/README.md"),
            "README.md · Project"
        );
        assert_eq!(
            row_text("file:/w/home/projects/app/.claude/commands/extra.md"),
            "extra.md · Project"
        );
    }

    #[test]
    fn a_folder_inside_the_project_counts_the_files_of_project_with_both_locations_rooted_alike() {
        assert_eq!(
            row_text("folder:/w/home/projects/app/.claude/skills"),
            "skills · Project · 1 file"
        );
        assert_eq!(
            row_text("folder:/w/home/projects/app/packages"),
            "packages · Project · 1 file"
        );
    }

    #[test]
    fn a_folder_row_counts_the_files_below_it() {
        for (path, expected) in [
            ("/w/home/.claude/skills", "skills · User · 2 files"),
            (
                "/w/home/.claude/skills/release-notes/scripts",
                "scripts · User · 1 file",
            ),
            ("/w/elsewhere/docs", "docs"),
        ] {
            assert_eq!(row_text(&format!("folder:{path}")), expected, "{path}");
        }
    }

    #[test]
    fn a_source_group_says_its_tokens_and_how_many_items() {
        let sources = query(SidebarMode::Sources);

        for (key, expected) in [
            (
                "user",
                "User (Default) · 1.5k tokens every session · 7 items",
            ),
            ("project", "Project · 30 tokens every session · 3 items"),
            (
                "plugin:review-kit@example-tools",
                "review-kit · 25 tokens every session · 1 item",
            ),
        ] {
            assert_eq!(group_text(&sources, key), expected, "{key}");
        }
    }

    #[test]
    fn a_group_without_tokens_leaves_them_out_and_counts_in_singular() {
        assert_eq!(
            group_text(&query(SidebarMode::Sources), "project-local"),
            "Project (Only You) · 1 item"
        );
        assert_eq!(
            group_text(&query(SidebarMode::Types), "mcp-server"),
            "MCP Servers · 1 item"
        );
    }

    #[test]
    fn a_type_group_says_its_tokens_and_how_many_items() {
        let types = query(SidebarMode::Types);

        for (key, expected) in [
            ("rule", "Rules · 120 tokens every session · 1 item"),
            ("skill", "Skills · 30 tokens every session · 2 items"),
            ("agent", "Agents · 25 tokens every session · 2 items"),
            (
                "claude-md",
                "Context Files · 1.4k tokens every session · 2 items",
            ),
        ] {
            assert_eq!(group_text(&types, key), expected, "{key}");
        }
    }

    #[test]
    fn a_files_group_counts_files_and_their_tokens() {
        let files = query(SidebarMode::Files);

        for (key, expected) in [
            (
                "user",
                "User (Default) · 1.5k tokens every session · 6 files",
            ),
            ("project", "Project · 30 tokens every session · 2 files"),
            ("project-local", "Project (Only You) · 1 file"),
        ] {
            assert_eq!(group_text(&files, key), expected, "{key}");
        }
    }

    #[test]
    fn a_groups_count_and_tokens_follow_the_search() {
        let search = |mode, text: &str| ListQuery {
            search: text.into(),
            ..query(mode)
        };

        assert_eq!(
            group_text(&search(SidebarMode::Sources, "release"), "user"),
            "User (Default) · 1 item"
        );
        assert_eq!(
            group_text(&search(SidebarMode::Sources, "zzz"), "user"),
            "User (Default) · 0 items"
        );
        assert_eq!(
            group_text(&search(SidebarMode::Files, "release"), "user"),
            "User (Default) · 2 files"
        );
        assert_eq!(
            group_text(&search(SidebarMode::Files, "zzz"), "user"),
            "User (Default) · 0 files"
        );
    }

    #[test]
    fn a_groups_count_and_tokens_follow_the_every_session_filter() {
        let only = |mode| ListQuery {
            every_session_only: true,
            ..query(mode)
        };

        assert_eq!(
            group_text(&only(SidebarMode::Sources), "user"),
            "User (Default) · 1.5k tokens every session · 2 items"
        );
        assert_eq!(
            group_text(&only(SidebarMode::Types), "skill"),
            "Skills · 30 tokens every session · 1 item"
        );
        assert_eq!(
            group_text(&only(SidebarMode::Files), "user"),
            "User (Default) · 1.5k tokens every session · 2 files"
        );
    }

    fn all_text(query: &ListQuery) -> String {
        summarize(query, &SidebarSelection::All, None)
    }

    #[test]
    fn all_items_says_the_total_every_session_tokens_and_how_many_items() {
        for mode in [SidebarMode::Sources, SidebarMode::Types] {
            assert_eq!(
                all_text(&query(mode)),
                "All Items · 1.6k tokens every session · 12 items",
                "{mode:?}"
            );
        }
    }

    #[test]
    fn all_locations_says_the_total_every_session_tokens_and_how_many_files() {
        assert_eq!(
            all_text(&query(SidebarMode::Files)),
            "All Locations · 1.6k tokens every session · 10 files"
        );
    }

    #[test]
    fn an_agents_file_says_its_prompt_runs_in_its_own_context() {
        assert_eq!(
            row_text(&format!("file:{AUDITOR_FILE}")),
            "security-auditor.md · review-kit · 25 tokens every session · +600 in its own context"
        );
    }

    #[test]
    fn all_items_follows_the_search_and_the_every_session_filter() {
        let sources = query(SidebarMode::Sources);

        assert_eq!(
            all_text(&ListQuery {
                search: "acme".into(),
                ..sources.clone()
            }),
            "All Items · 1 item"
        );
        assert_eq!(
            all_text(&ListQuery {
                search: "zzz".into(),
                ..sources.clone()
            }),
            "All Items · 0 items"
        );
        assert_eq!(
            all_text(&ListQuery {
                every_session_only: true,
                ..sources
            }),
            "All Items · 1.6k tokens every session · 4 items"
        );
    }

    #[test]
    fn a_shown_row_wins_over_all_items() {
        assert_eq!(
            summarize(
                &query(SidebarMode::Sources),
                &SidebarSelection::All,
                Some(COMMAND)
            ),
            "Standup · 500 tokens when used"
        );
    }

    #[test]
    fn an_unknown_row_falls_back_to_all_items() {
        assert_eq!(
            summarize(
                &query(SidebarMode::Sources),
                &SidebarSelection::All,
                Some("user/skill/gone")
            ),
            "All Items · 1.6k tokens every session · 12 items"
        );
    }

    #[test]
    fn the_environment_and_the_session_preview_say_the_total_with_the_core_share() {
        let sources = query(SidebarMode::Sources);

        assert_eq!(
            summarize(&sources, &SidebarSelection::Environment, None),
            "Environment · 11k tokens every session, incl. 9k for Claude Code itself"
        );
        assert_eq!(
            summarize(&sources, &SidebarSelection::SessionPreview, None),
            "Sessions · 11k tokens every session, incl. 9k for Claude Code itself"
        );
    }

    #[test]
    fn a_shown_row_wins_over_the_sidebar_selection() {
        assert_eq!(
            summarize(&query(SidebarMode::Sources), &group("user"), Some(COMMAND)),
            "Standup · 500 tokens when used"
        );
    }

    #[test]
    fn an_unknown_row_falls_back_to_the_sidebar_selection() {
        let sources = query(SidebarMode::Sources);
        let environment = "Environment · 11k tokens every session, incl. 9k for Claude Code itself";

        for row in [
            "user/skill/gone",
            "import:user/skill/gone:/w/nowhere.md",
            "file",
        ] {
            assert_eq!(
                summarize(&sources, &group("project-local"), Some(row)),
                "Project (Only You) · 1 item",
                "{row}"
            );
            assert_eq!(
                summarize(&sources, &SidebarSelection::Environment, Some(row)),
                environment,
                "{row}"
            );
        }
    }

    #[test]
    fn a_group_that_is_not_listed_says_nothing() {
        assert_eq!(group_text(&query(SidebarMode::Sources), "nowhere"), "");
    }

    #[test]
    fn the_summary_needs_the_locations_in_files_mode_and_for_file_and_folder_rows() {
        for (mode, row, expected) in [
            (SidebarMode::Files, None, true),
            (SidebarMode::Files, Some(USER_MD), true),
            (
                SidebarMode::Sources,
                Some("file:/w/home/.claude/notes.txt"),
                true,
            ),
            (
                SidebarMode::Types,
                Some("folder:/w/home/.claude/skills"),
                true,
            ),
            (SidebarMode::Sources, None, false),
            (SidebarMode::Types, Some(USER_MD), false),
            (SidebarMode::Sources, Some("import:a:/b.md"), false),
        ] {
            assert_eq!(
                needs_locations(&query(mode), row),
                expected,
                "{mode:?} {row:?}"
            );
        }
    }
}
