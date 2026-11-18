//! Files mode's locations: each source's folder with every file in it that matters to Claude Code (item folders,
//! skill subfolders, files beside the items), not only the files that make items. Reading the folders happens
//! here; what the list makes of them is pure.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use super::Icon;
use super::filter::Filter;
use super::labels::source_icon;
use super::rows::RowContext;
use crate::claude_paths::{ClaudePaths, Profile, ProjectPaths};
use crate::environment::profiles::tildify;
use crate::environment::selection::Selection;
use crate::scan::{self, SKIPPED_FOLDERS, Scan, Source, Target};

/// How deep and how many entries a location's folder walk goes.
const WALK_DEPTH: usize = 8;
const WALK_BUDGET: usize = 5_000;
/// Claude Code's own logs in the profile, not worth listing.
const SKIPPED_EXTENSIONS: &[&str] = &["jsonl", "lock"];

/// A source's folder and its files.
#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    /// The source's key.
    pub key: String,
    pub label: String,
    pub icon: Icon,
    pub root: PathBuf,
    /// `~/.claude`.
    pub display_root: String,
    /// Absolute, sorted, each once; files outside `root` (a parent folder's CLAUDE.md) included.
    pub files: Vec<PathBuf>,
    /// The home folder, for `~` paths.
    pub home: PathBuf,
    /// Each file's size in bytes, as the walk found it.
    pub sizes: HashMap<PathBuf, u64>,
}

impl Location {
    fn new(paths: &ClaudePaths, source: &Source, root: &Path, mut files: Vec<PathBuf>) -> Self {
        files.sort();
        files.dedup();
        let sizes = files
            .iter()
            .filter_map(|file| {
                fs::metadata(file)
                    .ok()
                    .map(|meta| (file.clone(), meta.len()))
            })
            .collect();
        Self {
            key: source.key(),
            label: source.label(),
            icon: source_icon(source),
            root: root.to_path_buf(),
            display_root: tildify(paths.home(), root),
            files,
            home: paths.home().to_path_buf(),
            sizes,
        }
    }

    /// The file's size in bytes; none when it couldn't be read.
    pub fn size(&self, path: &Path) -> Option<u64> {
        self.sizes.get(path).copied()
    }

    pub fn is_plugin(&self) -> bool {
        self.icon == Icon::Plugin
    }

    /// Plugin, managed and synced files are not the owner's to edit.
    pub fn is_read_only(&self) -> bool {
        self.is_plugin() || matches!(self.key.as_str(), "managed" | "synced")
    }

    /// The path as the search sees it: relative to the root, or whole outside it.
    pub fn path_text(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Whether New File… may add a file to `folder`: one of the owner's, in the profile, a project's `.claude` or the
    /// memory folder (`edits::ops::new_file` checks it again).
    pub fn takes_new_files(&self, folder: &Path) -> bool {
        let project = [Source::Project.key(), Source::ProjectLocal.key()];
        let base = if project.contains(&self.key) {
            self.root.join(".claude")
        } else {
            self.root.clone()
        };
        !self.is_read_only() && folder.starts_with(base)
    }

    /// The files the search and the filter keep.
    pub fn shown_files<'a>(&'a self, context: &RowContext, filter: &Filter) -> Vec<&'a PathBuf> {
        self.files
            .iter()
            .filter(|path| filter.file(&self.path_text(path), context.items_in(path)))
            .collect()
    }
}

/// Every location of the open environment, in source order: Managed and Synced when they hold files, User,
/// Project and Project (Only You) while a project is open, Memory when it holds notes, then each installed plugin, on or off.
pub fn locations(paths: &ClaudePaths, selection: &Selection, scan: &Scan) -> Vec<Location> {
    let target = selection.target(paths);
    let profile = &target.profile;
    managed(paths, scan)
        .into_iter()
        .chain(synced(paths, profile, scan))
        .chain([user(paths, profile, scan)])
        .chain(
            target
                .project
                .iter()
                .flat_map(|project| project_locations(paths, profile, project, scan)),
        )
        .chain(plugins(paths, &target, scan))
        .collect()
}

/// `files` with the files of the source's items added.
fn with_items(scan: &Scan, source: &Source, mut files: Vec<PathBuf>) -> Vec<PathBuf> {
    files.extend(
        scan.items
            .iter()
            .filter(|item| item.source == *source)
            .flat_map(|item| item.path.iter().chain(item.extra_files.iter()).cloned()),
    );
    files
}

/// The location, unless it holds no file.
fn unless_empty(
    paths: &ClaudePaths,
    source: &Source,
    root: &Path,
    files: Vec<PathBuf>,
) -> Option<Location> {
    (!files.is_empty()).then(|| Location::new(paths, source, root, files))
}

fn managed(paths: &ClaudePaths, scan: &Scan) -> Option<Location> {
    let managed = paths.managed();
    let files = with_items(scan, &Source::Managed, walk(managed.dir()));
    unless_empty(paths, &Source::Managed, managed.dir(), files)
}

fn synced(paths: &ClaudePaths, profile: &Profile, scan: &Scan) -> Option<Location> {
    let mut files = walk(&profile.synced_skills_dir());
    files.extend(walk(&profile.synced_plugins_dir()));
    let files = with_items(scan, &Source::Synced, files);
    unless_empty(paths, &Source::Synced, profile.dir(), files)
}

/// The profile's own files and item folders, the synced skills left to Synced.
fn user(paths: &ClaudePaths, profile: &Profile, scan: &Scan) -> Location {
    let synced_skills = profile.synced_skills_dir();
    let dirs = profile.item_dirs();
    let mut files = top_files(profile.dir());
    for dir in [
        &dirs.rules,
        &dirs.skills,
        &dirs.agents,
        &dirs.commands,
        &dirs.output_styles,
    ] {
        files.extend(
            walk(dir)
                .into_iter()
                .filter(|file| !file.starts_with(&synced_skills)),
        );
    }
    files.extend(walk(&profile.dir().join("hooks")));
    Location::new(
        paths,
        &Source::User,
        profile.dir(),
        with_items(scan, &Source::User, files),
    )
}

/// Project, Project (Only You), and Memory when it holds notes.
fn project_locations(
    paths: &ClaudePaths,
    profile: &Profile,
    project: &ProjectPaths,
    scan: &Scan,
) -> Vec<Location> {
    let local_settings = project.settings_local();
    let mut shared: Vec<PathBuf> = [project.claude_md(), project.mcp_json()]
        .into_iter()
        .filter(|file| file.is_file())
        .collect();
    shared.extend(
        walk(&project.dot_claude())
            .into_iter()
            .filter(|file| *file != local_settings),
    );
    let local: Vec<PathBuf> = [project.local_claude_md(), local_settings]
        .into_iter()
        .filter(|file| file.is_file())
        .collect();
    let memory_dir = profile.memory_dir(project.root());
    let memory = with_items(scan, &Source::Memory, walk(&memory_dir));
    [
        Some(Location::new(
            paths,
            &Source::Project,
            project.root(),
            with_items(scan, &Source::Project, shared),
        )),
        Some(Location::new(
            paths,
            &Source::ProjectLocal,
            project.root(),
            with_items(scan, &Source::ProjectLocal, local),
        )),
        unless_empty(paths, &Source::Memory, &memory_dir, memory),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn plugins(paths: &ClaudePaths, target: &Target, scan: &Scan) -> Vec<Location> {
    scan::installed_plugins(&mut Scan::default(), target)
        .into_iter()
        .map(|plugin| {
            let source = Source::Plugin { id: plugin.id };
            let files = with_items(scan, &source, walk(&plugin.root));
            Location::new(paths, &source, &plugin.root, files)
        })
        .collect()
}

fn listed(name: &str) -> bool {
    let skipped = Path::new(name)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|extension| SKIPPED_EXTENSIONS.contains(&extension));
    !name.starts_with('.') && !skipped
}

/// The files below `dir`, hidden and dependency folders left out.
fn walk(dir: &Path) -> Vec<PathBuf> {
    scan::walk_limited(dir, WALK_DEPTH, WALK_BUDGET, &listed, &|name| {
        SKIPPED_FOLDERS.contains(&name)
    })
}

fn top_files(dir: &Path) -> Vec<PathBuf> {
    scan::walk_limited(dir, 0, WALK_BUDGET, &listed, &|_| true)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_support::demo::{DemoWorld, PLUGIN_ID, seed};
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
        fn locations(&self, project: Option<PathBuf>) -> Vec<Location> {
            let selection = Selection {
                profile: self.world.default_profile().dir().to_path_buf(),
                project,
            };
            let found = scan::scan(&selection.target(self.world.paths()));
            locations(self.world.paths(), &selection, &found)
        }
    }

    fn keys(found: &[Location]) -> Vec<&str> {
        found.iter().map(|location| location.key.as_str()).collect()
    }

    fn location<'a>(found: &'a [Location], key: &str) -> &'a Location {
        found
            .iter()
            .find(|location| location.key == key)
            .unwrap_or_else(|| panic!("no location `{key}` in {:?}", keys(found)))
    }

    fn files_of(location: &Location) -> Vec<String> {
        location
            .files
            .iter()
            .map(|file| location.path_text(file))
            .collect()
    }

    fn assert_lists(location: &Location, expected: &[&str]) {
        let files = files_of(location);
        for name in expected {
            assert!(
                files.iter().any(|file| file == name),
                "`{name}` missing in {} files: {files:?}",
                location.key
            );
        }
    }

    fn bare(key: &str, icon: Icon, root: &str) -> Location {
        Location {
            key: key.into(),
            label: key.into(),
            icon,
            root: PathBuf::from(root),
            display_root: root.into(),
            files: Vec::new(),
            home: PathBuf::from("/w/home"),
            sizes: HashMap::new(),
        }
    }

    #[test]
    fn new_files_go_into_the_owners_folders_only() {
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let project_root = "/w/home/projects/app";
        let memory_root = "/w/home/.claude/projects/app/memory";
        for (location, folder, expected) in [
            (
                bare("user", Icon::User, "/w/home/.claude"),
                "/w/home/.claude",
                true,
            ),
            (
                bare("user", Icon::User, "/w/home/.claude"),
                "/w/home/.claude/rules",
                true,
            ),
            (
                bare("user", Icon::User, "/w/home/.claude"),
                "/w/home/shared",
                false,
            ),
            (
                bare("managed", Icon::Managed, "/w/managed"),
                "/w/managed",
                false,
            ),
            (
                bare("synced", Icon::Synced, "/w/home/.claude"),
                "/w/home/.claude/skills",
                false,
            ),
            (
                bare(
                    &plugin.key(),
                    Icon::Plugin,
                    "/w/home/.claude/plugins/review-kit",
                ),
                "/w/home/.claude/plugins/review-kit/skills",
                false,
            ),
            (
                bare("project", Icon::Project, project_root),
                "/w/home/projects/app/.claude",
                true,
            ),
            (
                bare("project", Icon::Project, project_root),
                "/w/home/projects/app/.claude/rules",
                true,
            ),
            (
                bare("project", Icon::Project, project_root),
                project_root,
                false,
            ),
            (
                bare("project", Icon::Project, project_root),
                "/w/home/projects/app/docs",
                false,
            ),
            (
                bare("project", Icon::Project, project_root),
                "/w/home/projects/app/.claudex",
                false,
            ),
            (
                bare("project-local", Icon::ProjectLocal, project_root),
                "/w/home/projects/app/.claude",
                true,
            ),
            (
                bare("project-local", Icon::ProjectLocal, project_root),
                project_root,
                false,
            ),
            (bare("memory", Icon::Memory, memory_root), memory_root, true),
        ] {
            assert_eq!(
                location.takes_new_files(Path::new(folder)),
                expected,
                "{} {folder}",
                location.key
            );
        }
    }

    #[test]
    fn the_locations_follow_source_order_while_a_project_is_open() {
        let demo = demo();

        let found = demo.locations(Some(demo.world.northwind()));

        assert_eq!(
            keys(&found),
            [
                "managed",
                "user",
                "project",
                "project-local",
                "memory",
                "plugin:review-kit@example-tools",
                "plugin:lint-helpers@example-tools"
            ]
        );
        assert_eq!(location(&found, "user").display_root, "~/.claude");
        assert_eq!(location(&found, "user").label, "User");
        assert_eq!(location(&found, "project").label, "Project");
        assert_eq!(
            location(&found, "project-local").label,
            "Project (Only You)"
        );
        assert_eq!(
            location(&found, "plugin:review-kit@example-tools").label,
            "review-kit"
        );
    }

    #[test]
    fn every_location_of_the_demo_world_is_shown_starting_with_a_tilde() {
        let demo = demo();

        let found = demo.locations(Some(demo.world.northwind()));

        assert_eq!(
            found
                .iter()
                .map(|location| (location.key.as_str(), location.display_root.as_str()))
                .collect::<Vec<_>>(),
            [
                ("managed", "~/Library/Application Support/ClaudeCode"),
                ("user", "~/.claude"),
                ("project", "~/Projects/northwind-notes"),
                ("project-local", "~/Projects/northwind-notes"),
                (
                    "memory",
                    "~/.claude/projects/-home-Projects-northwind-notes/memory"
                ),
                (
                    "plugin:review-kit@example-tools",
                    found[5].display_root.as_str()
                ),
                (
                    "plugin:lint-helpers@example-tools",
                    "~/Developer/lint-helpers"
                ),
            ]
        );
        assert!(found[5].display_root.starts_with("~/.claude/plugins/"));
    }

    #[test]
    fn without_a_project_there_are_no_project_or_memory_locations() {
        let demo = demo();

        let found = demo.locations(None);

        assert_eq!(
            keys(&found),
            [
                "managed",
                "user",
                "plugin:review-kit@example-tools",
                "plugin:lint-helpers@example-tools"
            ]
        );
    }

    #[test]
    fn the_user_location_holds_top_level_files_item_folders_hooks_and_skill_subfolders() {
        let demo = demo();
        let hook = demo.world.default_profile().dir().join("hooks/format.sh");
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(&hook, "#!/bin/sh\n").unwrap();

        let found = demo.locations(None);

        assert_lists(
            location(&found, "user"),
            &[
                "CLAUDE.md",
                "settings.json",
                "hooks/format.sh",
                "rules/commit-messages.md",
                "rules/typescript.md",
                "skills/release-notes/SKILL.md",
                "skills/release-notes/template.md",
                "skills/release-notes/scripts/collect.sh",
                "skills/meeting-summary/SKILL.md",
                "agents/code-reviewer.md",
                "commands/standup.md",
                "output-styles/concise.md",
            ],
        );
    }

    #[test]
    fn hidden_files_dependency_folders_logs_and_unrelated_folders_stay_out_of_the_user_location() {
        let demo = demo();
        let profile = demo.world.default_profile();
        for stray in [
            "rules/.draft.md",
            "rules/.cache/old.md",
            "skills/release-notes/node_modules/x.js",
            "rules/session.jsonl",
            "history.jsonl",
            "state.lock",
            "projects/notes.md",
        ] {
            let path = profile.dir().join(stray);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }

        let found = demo.locations(None);

        let files = files_of(location(&found, "user"));
        for stray in [
            "rules/.draft.md",
            "rules/.cache/old.md",
            "skills/release-notes/node_modules/x.js",
            "rules/session.jsonl",
            "history.jsonl",
            "state.lock",
            ".claude.json",
            "projects/notes.md",
        ] {
            assert!(!files.iter().any(|file| file == stray), "{stray}");
        }
    }

    #[test]
    fn synced_skills_belong_to_the_synced_location_not_the_user_one() {
        let demo = demo();
        let synced = demo
            .world
            .default_profile()
            .synced_skills_dir()
            .join("acme/SKILL.md");
        fs::create_dir_all(synced.parent().unwrap()).unwrap();
        fs::write(&synced, "---\nname: acme\n---\nBody\n").unwrap();

        let found = demo.locations(None);

        assert!(
            !files_of(location(&found, "user"))
                .contains(&"skills/synced/acme/SKILL.md".to_string())
        );
        assert_eq!(
            files_of(location(&found, "synced")),
            ["skills/synced/acme/SKILL.md"]
        );
    }

    #[test]
    fn the_project_location_leaves_out_the_only_you_files_and_the_only_you_location_holds_them() {
        let demo = demo();

        let found = demo.locations(Some(demo.world.northwind()));

        let project = location(&found, "project");
        assert_eq!(project.root, demo.world.northwind());
        assert_lists(
            project,
            &[
                "CLAUDE.md",
                ".mcp.json",
                ".claude/settings.json",
                ".claude/rules/markdown-notes.md",
                ".claude/skills/publish/SKILL.md",
            ],
        );
        let shared = files_of(project);
        assert!(!shared.contains(&".claude/settings.local.json".to_string()));
        assert!(!shared.contains(&"CLAUDE.local.md".to_string()));
        assert_lists(
            location(&found, "project-local"),
            &["CLAUDE.local.md", ".claude/settings.local.json"],
        );
    }

    #[test]
    fn memory_has_a_location_only_when_the_project_has_notes() {
        let demo = demo();

        let with_notes = demo.locations(Some(demo.world.northwind()));
        let without_notes = demo.locations(Some(demo.world.acme()));

        assert_eq!(
            files_of(location(&with_notes, "memory")),
            ["MEMORY.md", "deploy-steps.md", "test-database.md"]
        );
        assert!(!keys(&without_notes).contains(&"memory"));
    }

    #[test]
    fn a_plugin_that_is_turned_off_still_gets_its_location() {
        let demo = demo();
        fs::write(
            demo.world.default_profile().settings(),
            format!(r#"{{ "enabledPlugins": {{ "{PLUGIN_ID}": false }} }}"#),
        )
        .unwrap();

        let found = demo.locations(None);

        assert!(keys(&found).contains(&"plugin:review-kit@example-tools"));
    }

    #[test]
    fn a_plugin_installed_outside_the_profile_lists_the_files_of_its_own_folder() {
        let demo = demo();

        let found = demo.locations(None);

        let plugin = location(&found, "plugin:lint-helpers@example-tools");
        assert!(plugin.is_plugin());
        assert_eq!(plugin.root, demo.world.dev_plugin_dir());
        assert_lists(
            plugin,
            &[
                "skills/fix-lint/SKILL.md",
                "hooks/hooks.json",
                "notes/lint-rules.md",
            ],
        );
    }

    #[test]
    fn a_plugin_location_lists_the_files_of_its_folder() {
        let demo = demo();

        let found = demo.locations(None);

        let plugin = location(&found, "plugin:review-kit@example-tools");
        assert!(plugin.is_plugin());
        assert_eq!(plugin.root, demo.world.plugin_dir());
        assert_lists(
            plugin,
            &["skills/pr-checklist/SKILL.md", "agents/security-auditor.md"],
        );
    }

    #[test]
    fn a_locations_files_are_sorted_and_listed_once() {
        let demo = demo();

        let found = demo.locations(Some(demo.world.northwind()));

        for location in &found {
            let mut sorted = location.files.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(location.files, sorted, "{}", location.key);
        }
    }
}
