//! The scan: every item Claude Code would find for a profile and an optional project, by source: Managed,
//! Synced, User, Project, Project (Only You), Memory, each installed plugin (on or off) and Connectors. Pure reading of files in
//! place; the Connectors come from the text of `claude mcp list`, added once it answered (`Scan::add_connectors`).
//! A broken file becomes a `Problem`, never a failed scan. Which item wins and what it costs is the environment's
//! business.

mod claude_dir;
mod config;
mod context;
mod derive;
mod files;
pub mod frontmatter;
pub mod imports;
mod item;
pub mod loaded;
pub mod names;
mod reparse;
pub mod schema;
mod sources;
pub mod types;

use std::collections::HashMap;
use std::thread;

use serde::Serialize;

use crate::claude_paths::{ClaudePaths, Profile, ProjectPaths};
use crate::error::AppResult;

pub use config::{CONTEXT_HOOK_EVENTS, hook_adds_context};
pub use files::{json_quietly, walk_limited};
pub use imports::MAX_IMPORT_HOPS;
pub use item::{Field, Import, ImportState, Item, ItemType, Problem, ProblemKind, Source};
pub use loaded::{MEMORY_INDEX_BYTES, memory_head, without_block_comments};
pub use reparse::reparse;
pub use sources::memory::MEMORY_INDEX_LINES;
pub use sources::plugin_info::{PluginInfo, PluginSwitch};
pub use sources::plugins::{InstalledPlugin, install_for, installed as installed_plugins};
pub use sources::project::SKIPPED_FOLDERS;
pub use types::{TYPES, TypeInfo, type_info, type_named};

/// What to scan: a profile, optionally in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub paths: ClaudePaths,
    pub profile: Profile,
    pub project: Option<ProjectPaths>,
}

/// Every item found, in source order, and the problems met.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Scan {
    pub items: Vec<Item>,
    pub problems: Vec<Problem>,
    /// `claude mcp list` hasn't answered yet: the Connectors are still missing.
    pub connectors_pending: bool,
    /// The installed plugins that apply, switched on or not, with their facts.
    pub plugins: Vec<PluginInfo>,
}

impl Scan {
    /// The Connectors from `listing` (what `claude mcp list` printed, or why it failed), after the file sources;
    /// only while they are pending.
    pub fn add_connectors(&mut self, listing: AppResult<String>) {
        if !self.connectors_pending {
            return;
        }
        let connectors = sources::connectors::scan(listing, &self.items);
        self.extend(connectors);
        self.connectors_pending = false;
    }

    fn extend(&mut self, other: Scan) {
        self.items.extend(other.items);
        self.problems.extend(other.problems);
        self.plugins.extend(other.plugins);
    }

    /// The items by id.
    pub fn by_id(&self) -> HashMap<&str, &Item> {
        self.items
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect()
    }
}

type SourceScanner = fn(&Target) -> Scan;

/// The sources read from files, in the order their items are listed.
const FILE_SOURCES: &[(&str, SourceScanner)] = &[
    ("managed", sources::managed::scan),
    ("synced", sources::synced::scan),
    ("user", sources::user::scan),
    ("project", sources::project::scan),
    ("project (only you)", sources::local::scan),
    ("memory", sources::memory::scan),
    ("plugins", sources::plugins::scan),
    ("built-in connectors", sources::connectors::built_in),
];

/// Scans the files of `target`, each source on its own thread. The Connectors stay pending: `claude mcp list`
/// health-checks every server and can take seconds, so its answer is added later (`add_connectors`).
pub fn scan(target: &Target) -> Scan {
    thread::scope(|scope| {
        let scans: Vec<_> = FILE_SOURCES
            .iter()
            .map(|(name, scanner)| (*name, scope.spawn(move || scanner(target))))
            .collect();
        let mut result = Scan {
            connectors_pending: true,
            ..Scan::default()
        };
        for (name, handle) in scans {
            match handle.join() {
                Ok(scan) => result.extend(scan),
                Err(_) => log::error!("Scanning the {name} source failed"),
            }
        }
        result
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::fs;
    use std::path::Path;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use serde_json::{Value, json};

    use super::*;
    use crate::connectors::McpList;
    use crate::test_support::demo::{DEV_PLUGIN_ID, DemoWorld, PLUGIN_ID, seed};
    use crate::test_support::fakes::StandInMcpList;
    use crate::test_support::large::{self, IMPORT_FAN_OUT, Size};
    use crate::test_support::temp_config_dir;

    const DAY_MS: i64 = 24 * 60 * 60 * 1000;

    #[derive(Debug, Clone, Copy)]
    enum Project {
        None,
        Northwind,
        Acme,
    }

    const ALL_TARGETS: [Project; 3] = [Project::None, Project::Northwind, Project::Acme];

    struct Demo {
        _dir: tempfile::TempDir,
        world: DemoWorld,
        result: Scan,
    }

    fn target(world: &DemoWorld, project: Project) -> Target {
        let root = match project {
            Project::None => None,
            Project::Northwind => Some(world.northwind()),
            Project::Acme => Some(world.acme()),
        };
        Target {
            paths: world.paths().clone(),
            profile: world.default_profile(),
            project: root.map(|root| world.paths().project(&root)),
        }
    }

    fn stand_in_listing(target: &Target) -> AppResult<String> {
        StandInMcpList.list(
            &target.profile,
            target.project.as_ref().map(ProjectPaths::root),
        )
    }

    fn scanned(target: &Target) -> Scan {
        let mut result = scan(target);
        result.add_connectors(stand_in_listing(target));
        result
    }

    fn demo(project: Project) -> Demo {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let result = scanned(&target(&world, project));
        Demo {
            _dir: dir,
            world,
            result,
        }
    }

    fn items_of<'a>(result: &'a Scan, source: &Source) -> Vec<&'a Item> {
        result
            .items
            .iter()
            .filter(|item| item.source == *source)
            .collect()
    }

    fn kinds<'a>(result: &'a Scan, source: &Source) -> Vec<(ItemType, &'a str)> {
        items_of(result, source)
            .into_iter()
            .map(|item| (item.item_type, item.slug.as_str()))
            .collect()
    }

    fn item<'a>(result: &'a Scan, source: &Source, item_type: ItemType, slug: &str) -> &'a Item {
        result
            .items
            .iter()
            .find(|item| item.source == *source && item.item_type == item_type && item.slug == slug)
            .unwrap_or_else(|| panic!("no {item_type:?} `{slug}` in {source:?}"))
    }

    fn json_file(path: &Path) -> Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    fn field(key: &str, value: &str) -> Field {
        Field {
            key: key.into(),
            value: json!(value),
        }
    }

    fn plugin_source() -> Source {
        Source::Plugin {
            id: PLUGIN_ID.into(),
        }
    }

    #[test]
    fn sources_list_their_items_in_source_order() {
        let plugin = format!("plugin:{PLUGIN_ID}");
        let dev_plugin = format!("plugin:{DEV_PLUGIN_ID}");
        let cases = [
            (
                Project::None,
                vec![
                    "managed",
                    "user",
                    plugin.as_str(),
                    dev_plugin.as_str(),
                    "connectors",
                ],
            ),
            (
                Project::Northwind,
                vec![
                    "managed",
                    "user",
                    "project",
                    "project-local",
                    "memory",
                    plugin.as_str(),
                    dev_plugin.as_str(),
                    "connectors",
                ],
            ),
            (
                Project::Acme,
                vec![
                    "managed",
                    "user",
                    "project",
                    "project-local",
                    plugin.as_str(),
                    dev_plugin.as_str(),
                    "connectors",
                ],
            ),
        ];

        for (project, expected) in cases {
            let demo = demo(project);
            let mut keys: Vec<String> = demo
                .result
                .items
                .iter()
                .map(|item| item.source.key())
                .collect();
            keys.dedup();

            assert_eq!(keys, expected, "{project:?}");
        }
    }

    #[test]
    fn the_managed_claude_md_and_settings_are_read_only_on_every_target() {
        for project in ALL_TARGETS {
            let demo = demo(project);
            let claude_md = "~/Library/Application Support/ClaudeCode/CLAUDE.md";

            let managed = items_of(&demo.result, &Source::Managed);

            assert_eq!(
                kinds(&demo.result, &Source::Managed),
                [
                    (ItemType::ClaudeMd, claude_md),
                    (ItemType::Settings, "managed-settings.json"),
                    (ItemType::Settings, "policy-limits.json"),
                ],
                "{project:?}"
            );
            assert!(managed.iter().all(|item| item.read_only), "{project:?}");
            assert_eq!(managed[0].name, "CLAUDE.md", "{project:?}");
            assert_eq!(managed[1].description, "permissions, env", "{project:?}");
        }
    }

    #[test]
    fn the_user_source_lists_the_profiles_items_on_every_target() {
        for project in ALL_TARGETS {
            let demo = demo(project);

            let user = items_of(&demo.result, &Source::User);

            assert_eq!(
                kinds(&demo.result, &Source::User),
                [
                    (ItemType::ClaudeMd, "CLAUDE.md"),
                    (ItemType::Rule, "commit-messages.md"),
                    (ItemType::Rule, "typescript.md"),
                    (ItemType::Skill, "meeting-summary"),
                    (ItemType::Skill, "release-notes"),
                    (ItemType::Skill, "sql-helper"),
                    (ItemType::Agent, "code-reviewer"),
                    (ItemType::Agent, "test-writer"),
                    (ItemType::Command, "standup"),
                    (ItemType::OutputStyle, "concise"),
                    (ItemType::Settings, "settings.json"),
                    (ItemType::Hook, "PostToolUse"),
                    (ItemType::Hook, "Stop"),
                    (ItemType::McpServer, "docs-search"),
                    (ItemType::McpServer, "issue-tracker"),
                ],
                "{project:?}"
            );
            assert!(user.iter().all(|item| !item.read_only), "{project:?}");
        }
    }

    #[test]
    fn the_user_claude_md_loads_the_writing_style_it_imports() {
        let demo = demo(Project::None);
        let profile = demo.world.default_profile();

        let claude_md = item(&demo.result, &Source::User, ItemType::ClaudeMd, "CLAUDE.md");

        let style = profile.dir().join("notes/writing-style.md");
        assert_eq!(
            claude_md.imports,
            [Import {
                reference: "notes/writing-style.md".into(),
                path: style.clone(),
                state: ImportState::Loaded,
                text: fs::read_to_string(&style).unwrap(),
                imports: Vec::new(),
            }]
        );
    }

    #[test]
    fn user_rules_carry_their_names_and_path_globs() {
        let demo = demo(Project::None);

        let commit = item(
            &demo.result,
            &Source::User,
            ItemType::Rule,
            "commit-messages.md",
        );
        let typescript = item(&demo.result, &Source::User, ItemType::Rule, "typescript.md");

        assert_eq!(commit.name, "Commit messages");
        assert_eq!(commit.paths, Vec::<String>::new());
        assert_eq!(typescript.paths, ["**/*.ts", "**/*.tsx"]);
    }

    #[test]
    fn the_release_notes_skill_has_its_fields_in_schema_order_and_its_extra_files() {
        let demo = demo(Project::None);
        let folder = demo
            .world
            .default_profile()
            .skills_dir()
            .join("release-notes");

        let skill = item(
            &demo.result,
            &Source::User,
            ItemType::Skill,
            "release-notes",
        );

        assert_eq!(skill.name, "Release notes");
        assert_eq!(
            skill.fields,
            [
                field("name", "release-notes"),
                field(
                    "description",
                    "Drafts release notes from the merged changes since the last tag, grouped by feature, fix and chore."
                ),
                field("allowed-tools", "Bash(git log:*), Read"),
            ]
        );
        assert_eq!(
            frontmatter::text(&skill.fields, "allowed-tools"),
            "Bash(git log:*), Read"
        );
        assert_eq!(
            skill.extra_files,
            [
                folder.join("scripts/collect.sh"),
                folder.join("template.md")
            ]
        );
    }

    #[test]
    fn the_meeting_summary_skill_has_a_name_and_no_extra_files() {
        let demo = demo(Project::None);

        let skill = item(
            &demo.result,
            &Source::User,
            ItemType::Skill,
            "meeting-summary",
        );

        assert_eq!(skill.name, "Meeting summary");
        assert_eq!(skill.extra_files, Vec::<std::path::PathBuf>::new());
    }

    #[test]
    fn the_unparsable_skill_keeps_its_body_and_reports_an_invalid_frontmatter_problem() {
        for project in ALL_TARGETS {
            let demo = demo(project);
            let file = demo
                .world
                .default_profile()
                .skills_dir()
                .join("sql-helper/SKILL.md");

            let skill = item(&demo.result, &Source::User, ItemType::Skill, "sql-helper");

            assert_eq!(skill.name, "SQL helper", "{project:?}");
            assert_eq!(skill.fields, Vec::<Field>::new(), "{project:?}");
            assert_eq!(skill.description, "", "{project:?}");
            assert!(skill.body.contains("# SQL helper"), "{project:?}");
            let problems: Vec<_> = demo
                .result
                .problems
                .iter()
                .filter(|problem| problem.kind == ProblemKind::InvalidFrontmatter)
                .collect();
            assert_eq!(problems.len(), 1, "{project:?}");
            assert_eq!(problems[0].path.as_deref(), Some(file.as_path()));
            assert_eq!(problems[0].item.as_deref(), Some(skill.id.as_str()));
        }
    }

    #[test]
    fn user_agents_a_command_and_an_output_style_carry_their_frontmatter() {
        let demo = demo(Project::None);

        let reviewer = item(
            &demo.result,
            &Source::User,
            ItemType::Agent,
            "code-reviewer",
        );
        let standup = item(&demo.result, &Source::User, ItemType::Command, "standup");
        let concise = item(
            &demo.result,
            &Source::User,
            ItemType::OutputStyle,
            "concise",
        );

        assert_eq!(reviewer.field("model"), Some(&json!("sonnet")));
        assert_eq!(
            standup.description,
            "Summarizes yesterday's commits for the daily standup."
        );
        assert!(standup.notice.is_some());
        assert_eq!(concise.name, "Concise");
    }

    #[test]
    fn the_user_settings_item_holds_the_whole_file_and_lists_its_keys() {
        let demo = demo(Project::None);
        let file = demo.world.default_profile().settings();

        let settings = item(
            &demo.result,
            &Source::User,
            ItemType::Settings,
            "settings.json",
        );

        assert_eq!(
            settings.description,
            "model, outputStyle, permissions, env, hooks, enabledPlugins"
        );
        assert_eq!(settings.config, Some(json_file(&file)));
    }

    #[test]
    fn each_hook_matcher_group_of_the_user_settings_is_an_item() {
        let demo = demo(Project::None);
        let file = demo
            .world
            .default_profile()
            .settings()
            .to_string_lossy()
            .into_owned();

        let post = item(&demo.result, &Source::User, ItemType::Hook, "PostToolUse");
        let stop = item(&demo.result, &Source::User, ItemType::Hook, "Stop");

        assert_eq!(post.name, "PostToolUse · Edit|Write");
        assert_eq!(
            post.description,
            "bunx prettier --write \"$CLAUDE_FILE_PATHS\""
        );
        assert_eq!(post.id, format!("user/hook/{file}#PostToolUse/0"));
        assert_eq!(stop.name, "Stop");
        assert_eq!(stop.description, "say done");
        assert_eq!(stop.id, format!("user/hook/{file}#Stop/0"));
    }

    #[test]
    fn user_mcp_servers_describe_their_command_line_or_url() {
        let demo = demo(Project::None);

        let docs = item(
            &demo.result,
            &Source::User,
            ItemType::McpServer,
            "docs-search",
        );
        let issues = item(
            &demo.result,
            &Source::User,
            ItemType::McpServer,
            "issue-tracker",
        );

        assert_eq!(docs.description, "npx -y @example/docs-search-mcp");
        assert_eq!(issues.description, "https://mcp.example.com/issues");
    }

    #[test]
    fn the_enabled_plugin_brings_its_namespaced_read_only_items() {
        for project in ALL_TARGETS {
            let demo = demo(project);

            let items = items_of(&demo.result, &plugin_source());

            assert_eq!(
                kinds(&demo.result, &plugin_source()),
                [
                    (ItemType::Skill, "review-kit:pr-checklist"),
                    (ItemType::Agent, "review-kit:security-auditor"),
                ],
                "{project:?}"
            );
            assert_eq!(items[0].name, "PR checklist", "{project:?}");
            assert!(items.iter().all(|item| item.read_only), "{project:?}");
            assert_eq!(plugin_source().label(), "review-kit");
        }
    }

    #[test]
    fn the_turned_off_plugin_is_scanned_with_its_skill_and_its_session_start_hook() {
        for project in ALL_TARGETS {
            let demo = demo(project);
            let source = Source::Plugin {
                id: DEV_PLUGIN_ID.into(),
            };

            let items = items_of(&demo.result, &source);

            assert_eq!(
                kinds(&demo.result, &source),
                [
                    (ItemType::Skill, "lint-helpers:fix-lint"),
                    (ItemType::Hook, "SessionStart"),
                ],
                "{project:?}"
            );
            assert!(items.iter().all(|item| item.read_only), "{project:?}");
        }
    }

    #[test]
    fn both_demo_plugins_are_listed_with_their_facts_and_only_the_dev_plugin_is_off() {
        for project in ALL_TARGETS {
            let demo = demo(project);
            let user_settings = demo.world.default_profile().settings();

            let plugins = &demo.result.plugins;

            assert_eq!(
                plugins
                    .iter()
                    .map(|plugin| (plugin.id.as_str(), plugin.name.as_str(), plugin.enabled))
                    .collect::<Vec<_>>(),
                [
                    (PLUGIN_ID, "review-kit", true),
                    (DEV_PLUGIN_ID, "lint-helpers", false),
                ],
                "{project:?}"
            );
            let review = &plugins[0];
            assert_eq!(review.version.as_deref(), Some("1.2.0"), "{project:?}");
            assert_eq!(
                review.description.as_deref(),
                Some("Checklists and an auditor for pull requests"),
                "{project:?}"
            );
            assert_eq!(review.marketplace, "example-tools", "{project:?}");
            assert_eq!(
                review.marketplace_source.as_deref(),
                Some("github.com/example/claude-tools"),
                "{project:?}"
            );
            assert_eq!(review.scope.as_deref(), Some("user"), "{project:?}");
            assert_eq!(review.root, demo.world.plugin_dir(), "{project:?}");
            let dev = &plugins[1];
            assert_eq!(dev.version.as_deref(), Some("0.4.1"), "{project:?}");
            assert_eq!(dev.root, demo.world.dev_plugin_dir(), "{project:?}");
            assert_eq!(
                dev.switches,
                [PluginSwitch {
                    file: user_settings,
                    label: "User settings".into(),
                    on: false,
                }],
                "{project:?}"
            );
        }
    }

    #[test]
    fn the_connectors_are_chrome_then_the_claude_ai_connectors_with_their_health() {
        for project in ALL_TARGETS {
            let demo = demo(project);

            let connectors = items_of(&demo.result, &Source::Connectors);

            assert_eq!(
                connectors
                    .iter()
                    .map(|item| item.slug.as_str())
                    .collect::<Vec<_>>(),
                [
                    "claude-in-chrome",
                    "claude.ai Example Calendar",
                    "claude.ai Example Drive",
                    "claude.ai Example Wiki",
                    "claude.ai Example Mail",
                ],
                "{project:?}"
            );
            for connector in &connectors {
                assert_eq!(connector.item_type, ItemType::McpServer);
                assert_eq!(connector.path, None);
                assert!(connector.read_only);
            }
            let configs: Vec<_> = connectors
                .iter()
                .map(|item| item.config.clone().unwrap())
                .collect();
            assert_eq!(
                configs,
                [
                    json!({
                        "transport": "builtIn",
                        "health": "connected",
                        "status": "Enabled",
                        "issue": null
                    }),
                    json!({
                        "transport": "http",
                        "url": "https://calendar.example.com/mcp",
                        "health": "needsAuth",
                        "status": "Needs authentication",
                        "issue": null
                    }),
                    json!({
                        "transport": "connector",
                        "url": "https://drive.example.com/mcp",
                        "health": "connected",
                        "status": "Connected",
                        "issue": null
                    }),
                    json!({
                        "transport": "connector",
                        "url": "https://wiki.example.com/mcp",
                        "health": "failed",
                        "status": "Failed to connect",
                        "issue": "The server answered 503"
                    }),
                    json!({
                        "transport": "connector",
                        "url": "https://mail.example.com/mcp",
                        "health": "pending",
                        "status": "Pending",
                        "issue": null
                    }),
                ],
                "{project:?}"
            );
        }
    }

    #[test]
    fn the_demo_world_has_no_synced_items() {
        for project in ALL_TARGETS {
            let demo = demo(project);

            assert_eq!(
                items_of(&demo.result, &Source::Synced),
                Vec::<&Item>::new(),
                "{project:?}"
            );
        }
    }

    #[test]
    fn northwind_project_items_are_its_claude_md_rule_skill_settings_session_start_hook_and_mcp_server()
     {
        let demo = demo(Project::Northwind);

        assert_eq!(
            kinds(&demo.result, &Source::Project),
            [
                (ItemType::ClaudeMd, "CLAUDE.md"),
                (ItemType::Rule, "markdown-notes.md"),
                (ItemType::Skill, "publish"),
                (ItemType::Settings, "settings.json"),
                (ItemType::Hook, "SessionStart"),
                (ItemType::McpServer, "notes-index"),
            ]
        );
        let hook = item(
            &demo.result,
            &Source::Project,
            ItemType::Hook,
            "SessionStart",
        );
        assert_eq!(hook.description, "cat docs/status.md");
        let rule = item(
            &demo.result,
            &Source::Project,
            ItemType::Rule,
            "markdown-notes.md",
        );
        assert_eq!(rule.paths, ["notes/**/*.md"]);
    }

    #[test]
    fn northwinds_claude_md_loads_one_import_and_misses_the_other() {
        let demo = demo(Project::Northwind);
        let project = demo.world.northwind();

        let claude_md = item(
            &demo.result,
            &Source::Project,
            ItemType::ClaudeMd,
            "CLAUDE.md",
        );

        let architecture = project.join("docs/architecture.md");
        assert_eq!(
            claude_md.imports,
            [
                Import {
                    reference: "docs/architecture.md".into(),
                    path: architecture.clone(),
                    state: ImportState::Loaded,
                    text: fs::read_to_string(&architecture).unwrap(),
                    imports: Vec::new(),
                },
                Import {
                    reference: "docs/missing-glossary.md".into(),
                    path: project.join("docs/missing-glossary.md"),
                    state: ImportState::Missing,
                    text: String::new(),
                    imports: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn northwind_reports_the_broken_import_on_its_claude_md() {
        let demo = demo(Project::Northwind);
        let claude_md = item(
            &demo.result,
            &Source::Project,
            ItemType::ClaudeMd,
            "CLAUDE.md",
        );

        let broken: Vec<&Problem> = demo
            .result
            .problems
            .iter()
            .filter(|problem| problem.kind == ProblemKind::BrokenImport)
            .collect();

        assert_eq!(
            broken,
            [&Problem {
                path: claude_md.path.clone(),
                kind: ProblemKind::BrokenImport,
                message: "`@docs/missing-glossary.md` points to a file that doesn't exist".into(),
                item: Some(claude_md.id.clone()),
            }]
        );
    }

    #[test]
    fn the_only_problems_are_the_unparsable_skill_and_northwinds_broken_import() {
        let cases = [
            (Project::None, vec![ProblemKind::InvalidFrontmatter]),
            (
                Project::Northwind,
                vec![ProblemKind::InvalidFrontmatter, ProblemKind::BrokenImport],
            ),
            (Project::Acme, vec![ProblemKind::InvalidFrontmatter]),
        ];

        for (project, expected) in cases {
            let demo = demo(project);

            let kinds: Vec<ProblemKind> = demo.result.problems.iter().map(|p| p.kind).collect();

            assert_eq!(kinds, expected, "{project:?}");
        }
    }

    #[test]
    fn northwind_has_no_parent_folder_claude_md() {
        let demo = demo(Project::Northwind);

        let claude_mds: Vec<&str> = items_of(&demo.result, &Source::Project)
            .into_iter()
            .filter(|item| item.item_type == ItemType::ClaudeMd)
            .map(|item| item.slug.as_str())
            .collect();

        assert_eq!(claude_mds, ["CLAUDE.md"]);
    }

    #[test]
    fn northwinds_only_you_items_are_its_local_claude_md_and_settings() {
        let demo = demo(Project::Northwind);

        assert_eq!(
            kinds(&demo.result, &Source::ProjectLocal),
            [
                (ItemType::ClaudeMd, "CLAUDE.local.md"),
                (ItemType::Settings, "settings.local.json"),
            ]
        );
        assert!(
            items_of(&demo.result, &Source::ProjectLocal)
                .iter()
                .all(|item| !item.read_only)
        );
    }

    #[test]
    fn northwinds_memory_lists_the_index_first_then_the_notes_by_name() {
        let demo = demo(Project::Northwind);

        let notes: Vec<(&str, &str)> = items_of(&demo.result, &Source::Memory)
            .into_iter()
            .map(|item| (item.slug.as_str(), item.name.as_str()))
            .collect();

        assert_eq!(
            notes,
            [
                ("MEMORY.md", "Memory index"),
                ("deploy-steps.md", "Old deploy steps"),
                ("test-database.md", "Test database"),
            ]
        );
    }

    #[test]
    fn the_deploy_steps_note_is_ninety_days_old_and_the_others_three() {
        let demo = demo(Project::Northwind);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;

        let ages: Vec<(&str, i64)> = items_of(&demo.result, &Source::Memory)
            .into_iter()
            .map(|item| (item.slug.as_str(), (now - item.modified.unwrap()) / DAY_MS))
            .collect();

        assert_eq!(
            ages,
            [
                ("MEMORY.md", 3),
                ("deploy-steps.md", 90),
                ("test-database.md", 3)
            ]
        );
    }

    #[test]
    fn only_northwind_has_memory_notes() {
        for project in [Project::None, Project::Acme] {
            let demo = demo(project);

            assert_eq!(
                items_of(&demo.result, &Source::Memory),
                Vec::<&Item>::new(),
                "{project:?}"
            );
        }
    }

    #[test]
    fn acme_project_items_are_its_claude_md_rule_agent_and_mcp_servers() {
        let demo = demo(Project::Acme);

        assert_eq!(
            kinds(&demo.result, &Source::Project),
            [
                (ItemType::ClaudeMd, "CLAUDE.md"),
                (ItemType::Rule, "api-conventions.md"),
                (ItemType::Agent, "migration-helper"),
                (ItemType::McpServer, "acme-db"),
                (ItemType::McpServer, "api-docs"),
            ]
        );
        let rule = item(
            &demo.result,
            &Source::Project,
            ItemType::Rule,
            "api-conventions.md",
        );
        assert_eq!(rule.paths, ["src/routes/**"]);
    }

    #[test]
    fn acmes_only_you_items_include_a_hook_and_the_local_scope_mcp_server() {
        let demo = demo(Project::Acme);
        let global = demo.world.default_profile().global_config();

        assert_eq!(
            kinds(&demo.result, &Source::ProjectLocal),
            [
                (ItemType::ClaudeMd, "CLAUDE.local.md"),
                (ItemType::Settings, "settings.local.json"),
                (ItemType::Hook, "PreToolUse"),
                (ItemType::McpServer, "scratch-db"),
            ]
        );
        let hook = item(
            &demo.result,
            &Source::ProjectLocal,
            ItemType::Hook,
            "PreToolUse",
        );
        assert_eq!(hook.name, "PreToolUse · Bash");
        let scratch = item(
            &demo.result,
            &Source::ProjectLocal,
            ItemType::McpServer,
            "scratch-db",
        );
        assert_eq!(scratch.path.as_deref(), Some(global.as_path()));
        assert_eq!(scratch.description, "npx -y @example/sqlite-mcp scratch.db");
    }

    #[test]
    fn item_ids_are_unique_within_a_scan_and_stable_across_scans() {
        for project in ALL_TARGETS {
            let first = demo(project);

            let again = scanned(&target(&first.world, project));

            assert_eq!(first.result, again, "{project:?}");
            let mut seen = HashSet::new();
            for item in &first.result.items {
                assert!(seen.insert(item.id.as_str()), "{project:?}: {}", item.id);
            }
        }
    }

    #[test]
    fn item_ids_name_the_source_the_type_and_the_file_or_entry() {
        let demo = demo(Project::None);
        let profile = demo.world.default_profile();
        let skill = profile.skills_dir().join("meeting-summary/SKILL.md");
        let plugin_skill = demo.world.plugin_dir().join("skills/pr-checklist/SKILL.md");

        let ids: Vec<&str> = demo
            .result
            .items
            .iter()
            .filter(|item| {
                matches!(
                    (item.item_type, item.slug.as_str()),
                    (ItemType::Skill, "meeting-summary")
                        | (ItemType::Skill, "review-kit:pr-checklist")
                        | (ItemType::McpServer, "claude.ai Example Calendar")
                )
            })
            .map(|item| item.id.as_str())
            .collect();

        assert_eq!(
            ids,
            [
                format!("user/skill/{}", skill.display()),
                format!("plugin:{PLUGIN_ID}/skill/{}", plugin_skill.display()),
                "connectors/mcp-server/claude.ai Example Calendar".to_string(),
            ]
        );
    }

    #[test]
    fn the_file_scan_leaves_the_listed_connectors_out_and_marks_them_pending() {
        for project in ALL_TARGETS {
            let dir = temp_config_dir();
            let world = seed(dir.path()).unwrap();

            let result = scan(&target(&world, project));

            assert!(result.connectors_pending, "{project:?}");
            assert_eq!(
                items_of(&result, &Source::Connectors)
                    .iter()
                    .map(|item| item.slug.as_str())
                    .collect::<Vec<_>>(),
                ["claude-in-chrome"],
                "{project:?}"
            );
            assert!(!result.items.is_empty(), "{project:?}");
        }
    }

    #[test]
    fn adding_the_connectors_appends_them_after_the_file_sources_and_ends_the_wait() {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let target = target(&world, Project::Northwind);
        let mut result = scan(&target);
        let file_items = result.items.clone();

        result.add_connectors(stand_in_listing(&target));

        assert!(!result.connectors_pending);
        assert_eq!(result.items[..file_items.len()], file_items[..]);
        let added = &result.items[file_items.len()..];
        assert!(!added.is_empty());
        assert!(added.iter().all(|item| item.source == Source::Connectors));
    }

    #[test]
    fn adding_the_connectors_again_changes_nothing() {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let target = target(&world, Project::None);
        let mut result = scanned(&target);
        let before = result.clone();

        result.add_connectors(Ok(String::new()));
        result.add_connectors(Err(crate::error::AppError::Io("boom".into())));

        assert_eq!(result, before);
    }

    #[test]
    fn a_failed_listing_adds_a_connectors_unavailable_problem_and_ends_the_wait() {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let mut result = scan(&target(&world, Project::None));
        let items = result.items.clone();
        let problems = result.problems.len();

        result.add_connectors(Err(crate::error::AppError::Io("boom".into())));

        assert!(!result.connectors_pending);
        assert_eq!(result.items, items);
        assert_eq!(
            result.problems[problems..],
            [Problem {
                path: None,
                kind: ProblemKind::ConnectorsUnavailable,
                message: "File error: boom".into(),
                item: None,
            }]
        );
    }

    fn generated(size: Size) -> (tempfile::TempDir, large::LargeWorld) {
        let dir = temp_config_dir();
        let world = large::generate(dir.path(), size).unwrap();
        (dir, world)
    }

    fn count(result: &Scan, source: &Source, item_type: ItemType) -> usize {
        result
            .items
            .iter()
            .filter(|item| item.source == *source && item.item_type == item_type)
            .count()
    }

    fn import_depth(imports: &[Import]) -> usize {
        imports
            .iter()
            .map(|import| 1 + import_depth(&import.imports))
            .max()
            .unwrap_or(0)
    }

    fn import_count(imports: &[Import]) -> usize {
        imports
            .iter()
            .map(|import| 1 + import_count(&import.imports))
            .sum()
    }

    fn all_loaded(imports: &[Import]) -> bool {
        imports
            .iter()
            .all(|import| import.state == ImportState::Loaded && all_loaded(&import.imports))
    }

    #[test]
    #[ignore = "generates thousands of files"]
    fn a_large_generated_environment_scans_without_problems_and_finds_everything() {
        let size = Size::LARGE;
        let (_dir, world) = generated(size);

        let result = scanned(&world.target());

        assert_eq!(result.problems, Vec::<Problem>::new());
        let plugin = Source::Plugin {
            id: "bulk-kit@example-tools".into(),
        };
        let counts = [
            (count(&result, &Source::User, ItemType::Skill), size.skills),
            (
                count(&result, &Source::Project, ItemType::Skill),
                size.skills,
            ),
            (count(&result, &plugin, ItemType::Skill), size.plugin_skills),
            (count(&result, &Source::User, ItemType::Rule), size.rules),
            (count(&result, &Source::Project, ItemType::Rule), size.rules),
            (count(&result, &Source::User, ItemType::Agent), size.agents),
            (
                count(&result, &Source::User, ItemType::Command),
                size.commands,
            ),
            (
                count(&result, &Source::Project, ItemType::ClaudeMd),
                1 + size.nested_claude_mds,
            ),
            (
                count(&result, &Source::Memory, ItemType::MemoryNote),
                1 + size.memory_notes,
            ),
        ];
        assert_eq!(
            counts.iter().map(|(found, _)| *found).collect::<Vec<_>>(),
            counts.iter().map(|(_, wanted)| *wanted).collect::<Vec<_>>()
        );
    }

    #[test]
    #[ignore = "generates thousands of files"]
    fn the_generated_import_chain_reaches_the_hop_limit_with_everything_loaded() {
        let size = Size::LARGE;
        let (_dir, world) = generated(size);

        let result = scanned(&world.target());

        let claude_md = item(&result, &Source::Project, ItemType::ClaudeMd, "CLAUDE.md");
        assert_eq!(import_depth(&claude_md.imports), imports::MAX_IMPORT_HOPS);
        assert_eq!(
            import_count(&claude_md.imports),
            (size.import_depth + 1) * (1 + IMPORT_FAN_OUT)
        );
        assert!(all_loaded(&claude_md.imports));
    }

    #[test]
    #[ignore = "generates thousands of files"]
    fn a_large_generated_environment_scans_within_the_time_budget() {
        let (_dir, world) = generated(Size::LARGE);
        let target = world.target();

        let started = Instant::now();
        let result = scan(&target);
        let elapsed = started.elapsed();

        assert!(result.connectors_pending);
        assert!(!result.items.is_empty());
        assert!(
            elapsed < Duration::from_secs(2),
            "the scan took {elapsed:?}"
        );
    }
}
