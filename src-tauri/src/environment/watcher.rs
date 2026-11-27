//! The file watcher (FSEvents through `notify`): watches the profile, project and managed folders of the open
//! environment, and the plugins installed outside the profile, and reports a change once they have been quiet for
//! a moment. `WatchPlan` decides which paths
//! matter; Claude Code's own busy files (session transcripts, `.claude.json`) don't.

use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

use crate::scan::{SKIPPED_FOLDERS, Scan, Target, installed_plugins};

/// Editors and Claude Code write a file in several steps; one report covers them all.
pub const DEBOUNCE: Duration = Duration::from_millis(300);
/// The longest a burst waits for its changes to settle: a file rewritten faster than `DEBOUNCE` still reports.
pub const MAX_WAIT: Duration = Duration::from_secs(2);

/// What a profile holds that the scan reads; everything else in it (transcripts, caches) is ignored.
const PROFILE_ENTRIES: &[&str] = &[
    "CLAUDE.md",
    "settings.json",
    "rules",
    "skills",
    "agents",
    "commands",
    "output-styles",
    "plugins",
    "remote-settings.json",
    "policy-limits.json",
];
const PROJECT_FILES: &[&str] = &["CLAUDE.md", "CLAUDE.local.md"];
const DOT_CLAUDE: &str = ".claude";
const MCP_JSON: &str = ".mcp.json";

/// The folders of one environment and which changes in them matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchPlan {
    folders: Folders,
    /// The folders with their links resolved, when that differs: changes are reported by real path.
    real: Option<Folders>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Folders {
    profile: PathBuf,
    memory: Option<PathBuf>,
    project: Option<PathBuf>,
    managed: PathBuf,
    /// Plugins installed outside the profile (a local marketplace, a folder in development).
    plugins: Vec<PathBuf>,
}

impl WatchPlan {
    pub fn new(target: &Target) -> Self {
        let project = target
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf());
        let profile = target.profile.dir();
        let plugins = installed_plugins(&mut Scan::default(), target)
            .into_iter()
            .map(|plugin| plugin.root)
            .filter(|root| !root.starts_with(profile))
            .collect();
        let folders = Folders {
            plugins,
            profile: profile.to_path_buf(),
            memory: project
                .as_deref()
                .map(|root| target.profile.memory_dir(root)),
            project,
            managed: target.paths.managed().dir().to_path_buf(),
        };
        let real = Some(folders.resolved()).filter(|real| *real != folders);
        Self { folders, real }
    }

    /// The folders to watch, recursively; the ones that don't exist are left out.
    pub fn roots(&self) -> Vec<PathBuf> {
        let folders = &self.folders;
        [
            Some(&folders.profile),
            folders.project.as_ref(),
            Some(&folders.managed),
        ]
        .into_iter()
        .flatten()
        .chain(&folders.plugins)
        .filter(|dir| dir.is_dir())
        .cloned()
        .collect()
    }

    /// Whether a change of `path` can change the environment.
    pub fn is_relevant(&self, path: &Path) -> bool {
        self.folders.hold(path) || self.real.as_ref().is_some_and(|real| real.hold(path))
    }
}

impl Folders {
    /// Each folder with its links resolved; one that doesn't exist stays as it is.
    fn resolved(&self) -> Self {
        let canonical = |path: &PathBuf| fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        Self {
            profile: canonical(&self.profile),
            memory: self.memory.as_ref().map(canonical),
            project: self.project.as_ref().map(canonical),
            managed: canonical(&self.managed),
            plugins: self.plugins.iter().map(canonical).collect(),
        }
    }

    /// Whether a change of `path`, somewhere in these folders, can change the environment.
    fn hold(&self, path: &Path) -> bool {
        // The open folder itself was moved, renamed or deleted.
        if path == self.profile || self.project.as_deref() == Some(path) {
            return true;
        }
        if path.starts_with(&self.managed) {
            return true;
        }
        if let Some(root) = self.plugins.iter().find(|root| path.starts_with(root)) {
            return path.strip_prefix(root).is_ok_and(plugin_path_matters);
        }
        if self
            .memory
            .as_ref()
            .is_some_and(|memory| path.starts_with(memory))
        {
            return true;
        }
        if let Ok(inside) = path.strip_prefix(&self.profile) {
            // Marketplaces below `plugins/` are git checkouts that Claude Code fetches on its own.
            return first_name(inside).is_some_and(|name| PROFILE_ENTRIES.contains(&name))
                && plugin_path_matters(inside);
        }
        self.project
            .as_ref()
            .and_then(|root| path.strip_prefix(root).ok())
            .is_some_and(project_path_matters)
    }
}

fn first_name(path: &Path) -> Option<&str> {
    match path.components().next()? {
        Component::Normal(name) => name.to_str(),
        _ => None,
    }
}

/// Anything in `.claude/`, `.mcp.json`, and CLAUDE.md files outside hidden, dependency and build folders.
fn project_path_matters(inside: &Path) -> bool {
    match first_name(inside) {
        Some(DOT_CLAUDE) => return true,
        Some(MCP_JSON) => return inside.components().count() == 1,
        _ => {}
    }
    let Some(name) = inside.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    outside_skipped_folders(inside) && PROJECT_FILES.contains(&name)
}

/// Anything in a plugin outside its version control and dependency or build folders (its manifest is in the
/// hidden `.claude-plugin/`).
fn plugin_path_matters(inside: &Path) -> bool {
    inside.components().all(|c| match c {
        Component::Normal(name) => name
            .to_str()
            .is_some_and(|name| name != ".git" && !SKIPPED_FOLDERS.contains(&name)),
        _ => true,
    })
}

/// No folder of `inside` is hidden or a dependency or build folder.
fn outside_skipped_folders(inside: &Path) -> bool {
    inside
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .all(|c| match c {
            Component::Normal(folder) => folder
                .to_str()
                .is_some_and(|f| !f.starts_with('.') && !SKIPPED_FOLDERS.contains(&f)),
            _ => true,
        })
}

/// Stops watching when dropped.
pub struct EnvWatch {
    _watcher: RecommendedWatcher,
}

impl EnvWatch {
    /// Calls `on_change` once the plan's folders have been quiet for `DEBOUNCE` after a relevant change, or
    /// `MAX_WAIT` after it.
    pub fn start(plan: WatchPlan, on_change: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let (tx, rx) = mpsc::channel::<()>();
        let roots = plan.roots();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| match event {
                Ok(event) if event.paths.iter().any(|path| plan.is_relevant(path)) => {
                    let _ = tx.send(());
                }
                Ok(_) => {}
                Err(e) => log::warn!("The environment watcher failed: {e}"),
            })?;
        for root in &roots {
            watcher.watch(root, RecursiveMode::Recursive)?;
        }
        // Ends when the watcher, and with it the sender, is dropped.
        thread::spawn(move || debounce(&rx, DEBOUNCE, MAX_WAIT, on_change));
        Ok(Self { _watcher: watcher })
    }
}

/// Calls `on_change` once per burst of signals on `rx`: after the first, when none came for `quiet` or `max_wait`
/// has passed. Returns when every sender is gone.
pub fn debounce(rx: &Receiver<()>, quiet: Duration, max_wait: Duration, on_change: impl Fn()) {
    while rx.recv().is_ok() {
        let started = Instant::now();
        while started.elapsed() < max_wait && rx.recv_timeout(quiet).is_ok() {}
        on_change();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::test_support::temp_config_dir;

    fn target(paths: &ClaudePaths, project: Option<&str>) -> Target {
        Target {
            paths: paths.clone(),
            profile: paths.default_profile(),
            project: project.map(|root| paths.project(Path::new(root))),
        }
    }

    fn plan(project: Option<&str>) -> WatchPlan {
        WatchPlan::new(&target(&ClaudePaths::in_world(Path::new("/w")), project))
    }

    #[test]
    fn changes_to_what_the_profile_holds_are_relevant() {
        let plan = plan(Some("/w/projects/app"));

        for path in [
            "/w/home/.claude/CLAUDE.md",
            "/w/home/.claude/settings.json",
            "/w/home/.claude/rules/commit-messages.md",
            "/w/home/.claude/skills/release-notes/SKILL.md",
            "/w/home/.claude/agents/code-reviewer.md",
            "/w/home/.claude/commands/standup.md",
            "/w/home/.claude/output-styles/concise.md",
            "/w/home/.claude/plugins/installed_plugins.json",
            "/w/home/.claude/remote-settings.json",
            "/w/home/.claude/policy-limits.json",
        ] {
            assert!(plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn transcripts_and_other_busy_profile_files_are_not_relevant() {
        let plan = plan(Some("/w/projects/app"));

        for path in [
            "/w/home/.claude/projects/-projects-other/3f2a.jsonl",
            "/w/home/.claude/projects/-projects-app/3f2a.jsonl",
            "/w/home/.claude/history.jsonl",
            "/w/home/.claude/todos/a.json",
            "/w/home/.claude/settings.json.tmp",
            "/w/home/.claude.json",
        ] {
            assert!(!plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn the_profile_and_project_folders_themselves_are_relevant_when_moved_or_deleted() {
        let plan = plan(Some("/w/projects/app"));

        for path in ["/w/home/.claude", "/w/projects/app"] {
            assert!(plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn marketplace_checkouts_below_plugins_are_not_relevant_but_the_plugin_files_are() {
        let plan = plan(None);
        let marketplace = "/w/home/.claude/plugins/marketplaces/example-tools";

        assert!(!plan.is_relevant(Path::new(&format!("{marketplace}/.git/index"))));
        assert!(!plan.is_relevant(Path::new(&format!("{marketplace}/.git/refs/heads/main"))));
        for folder in SKIPPED_FOLDERS {
            let path = format!("{marketplace}/{folder}/x.js");
            assert!(!plan.is_relevant(Path::new(&path)), "{path}");
        }
        for path in [
            "/w/home/.claude/plugins/installed_plugins.json",
            "/w/home/.claude/plugins/cache/review-kit/.claude-plugin/plugin.json",
            "/w/home/.claude/plugins/marketplaces/example-tools/.claude-plugin/marketplace.json",
        ] {
            assert!(plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn a_project_opened_through_a_link_is_watched_under_its_real_path_too() {
        let dir = temp_config_dir();
        let real = dir.path().join("real-app");
        let link = dir.path().join("linked-app");
        fs::create_dir_all(&real).unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let canonical = fs::canonicalize(&real).unwrap();
        let paths = ClaudePaths::in_world(dir.path());
        let plan = WatchPlan::new(&target(&paths, Some(&link.to_string_lossy())));

        for (path, relevant) in [
            (canonical.join("CLAUDE.md"), true),
            (canonical.join(".claude/settings.json"), true),
            (canonical.clone(), true),
            (link.join("CLAUDE.md"), true),
            (link.clone(), true),
            (canonical.join("src/main.rs"), false),
            (link.join("src/main.rs"), false),
        ] {
            assert_eq!(plan.is_relevant(&path), relevant, "{}", path.display());
        }
    }

    #[test]
    fn the_open_projects_memory_folder_is_relevant() {
        let plan = plan(Some("/w/projects/app"));

        assert!(plan.is_relevant(Path::new(
            "/w/home/.claude/projects/-projects-app/memory/MEMORY.md"
        )));
        assert!(plan.is_relevant(Path::new(
            "/w/home/.claude/projects/-projects-app/memory/notes/a.md"
        )));
        assert!(!plan.is_relevant(Path::new(
            "/w/home/.claude/projects/-w-projects-app/memory/MEMORY.md"
        )));
    }

    #[test]
    fn without_a_project_no_memory_folder_is_watched() {
        let plan = plan(None);

        assert!(!plan.is_relevant(Path::new(
            "/w/home/.claude/projects/-projects-app/memory/MEMORY.md"
        )));
    }

    #[test]
    fn project_files_the_scan_reads_are_relevant() {
        let plan = plan(Some("/w/projects/app"));

        for path in [
            "/w/projects/app/.claude/settings.json",
            "/w/projects/app/.claude/settings.local.json",
            "/w/projects/app/.claude/skills/publish/SKILL.md",
            "/w/projects/app/.claude/CLAUDE.md",
            "/w/projects/app/.mcp.json",
            "/w/projects/app/CLAUDE.md",
            "/w/projects/app/CLAUDE.local.md",
            "/w/projects/app/packages/api/CLAUDE.md",
            "/w/projects/app/packages/api/CLAUDE.local.md",
        ] {
            assert!(plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn other_project_files_and_nested_mcp_json_are_not_relevant() {
        let plan = plan(Some("/w/projects/app"));

        for path in [
            "/w/projects/app/src/main.rs",
            "/w/projects/app/README.md",
            "/w/projects/app/packages/api/.mcp.json",
            "/w/projects/app/packages/api/AGENTS.md",
            "/w/projects/app/.git/index",
            "/w/projects/app/.git/CLAUDE.md",
            "/w/projects/app/.hidden/CLAUDE.md",
            "/w/projects/app/packages/.cache/CLAUDE.md",
            "/w/projects/app/node_modules/dep/CLAUDE.md",
            "/w/projects/app/target/debug/CLAUDE.md",
            "/w/projects/app/packages/vendor/CLAUDE.md",
        ] {
            assert!(!plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn paths_of_another_project_or_outside_the_environment_are_not_relevant() {
        let plan = plan(Some("/w/projects/app"));

        for path in [
            "/w/projects/other/CLAUDE.md",
            "/w/projects/other/.claude/settings.json",
            "/w/projects/application/CLAUDE.md",
            "/w/elsewhere/CLAUDE.md",
        ] {
            assert!(!plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn without_a_project_its_files_are_not_relevant() {
        let plan = plan(None);

        assert!(!plan.is_relevant(Path::new("/w/projects/app/CLAUDE.md")));
        assert!(plan.is_relevant(Path::new("/w/home/.claude/CLAUDE.md")));
    }

    #[test]
    fn everything_in_the_managed_folder_is_relevant() {
        let plan = plan(None);

        for path in [
            "/w/managed/managed-settings.json",
            "/w/managed/CLAUDE.md",
            "/w/managed/managed-settings.d/10-policy.json",
            "/w/managed/notes.txt",
        ] {
            assert!(plan.is_relevant(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn the_watched_roots_are_the_profile_project_and_managed_folders_that_exist() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let project = dir.path().join("projects/app");
        let project_text = project.to_string_lossy().into_owned();
        let plan = WatchPlan::new(&target(&paths, Some(&project_text)));
        assert_eq!(plan.roots(), Vec::<PathBuf>::new());

        fs::create_dir_all(paths.default_profile().dir()).unwrap();
        fs::create_dir_all(&project).unwrap();
        assert_eq!(
            plan.roots(),
            [paths.default_profile().dir().to_path_buf(), project.clone()]
        );

        fs::create_dir_all(paths.managed().dir()).unwrap();
        assert_eq!(
            plan.roots(),
            [
                paths.default_profile().dir().to_path_buf(),
                project,
                paths.managed().dir().to_path_buf(),
            ]
        );
    }

    struct PluginWorld {
        _dir: tempfile::TempDir,
        paths: ClaudePaths,
        outside: PathBuf,
        inside: PathBuf,
    }

    impl PluginWorld {
        fn new() -> Self {
            let dir = temp_config_dir();
            let paths = ClaudePaths::in_world(dir.path());
            let profile = paths.default_profile();
            let outside = dir.path().join("plugins-dev/lint-helpers");
            let inside = profile.dir().join("plugins/cache/review-kit");
            for folder in [&outside, &inside] {
                fs::create_dir_all(folder).unwrap();
            }
            fs::write(
                profile.installed_plugins(),
                serde_json::json!({ "plugins": {
                    "lint-helpers@example-tools": [{ "installPath": outside }],
                    "review-kit@example-tools": [{ "installPath": inside }],
                } })
                .to_string(),
            )
            .unwrap();
            Self {
                _dir: dir,
                paths,
                outside,
                inside,
            }
        }

        fn plan(&self) -> WatchPlan {
            WatchPlan::new(&target(&self.paths, None))
        }
    }

    #[test]
    fn a_plugin_installed_outside_the_profile_is_watched_and_one_inside_it_is_not_added() {
        let world = PluginWorld::new();

        let roots = world.plan().roots();

        assert_eq!(
            roots,
            [
                world.paths.default_profile().dir().to_path_buf(),
                world.outside
            ]
        );
    }

    #[test]
    fn changes_in_a_plugin_outside_the_profile_are_relevant_except_in_git_and_dependency_folders() {
        let world = PluginWorld::new();
        let plan = world.plan();

        for (relative, relevant) in [
            ("skills/fix-lint/SKILL.md", true),
            ("hooks/hooks.json", true),
            (".claude-plugin/plugin.json", true),
            ("notes/lint-rules.md", true),
            (".git/index", false),
            (".git/refs/heads/main", false),
            ("node_modules/dep/index.js", false),
            ("skills/fix-lint/node_modules/x.js", false),
            ("target/debug/out", false),
        ] {
            assert_eq!(
                plan.is_relevant(&world.outside.join(relative)),
                relevant,
                "{relative}"
            );
        }
    }

    #[test]
    fn a_plugin_inside_the_profile_follows_the_profiles_own_rules() {
        let world = PluginWorld::new();
        let plan = world.plan();

        assert!(plan.is_relevant(&world.inside.join("skills/pr-checklist/SKILL.md")));
        assert!(!plan.is_relevant(&world.paths.default_profile().dir().join("todos/a.json")));
    }

    #[test]
    fn a_burst_of_signals_reports_one_change_and_ends_when_the_senders_are_gone() {
        let (tx, rx) = mpsc::channel();
        for _ in 0..5 {
            tx.send(()).unwrap();
        }
        drop(tx);
        let reports = Cell::new(0);

        debounce(&rx, Duration::from_millis(20), MAX_WAIT, || {
            reports.set(reports.get() + 1);
        });

        assert_eq!(reports.get(), 1);
    }

    #[test]
    fn signals_further_apart_than_the_quiet_time_report_separately() {
        let (tx, rx) = mpsc::channel();
        let sender = thread::spawn(move || {
            for _ in 0..2 {
                tx.send(()).unwrap();
                tx.send(()).unwrap();
                thread::sleep(Duration::from_millis(400));
            }
        });
        let reports = Cell::new(0);

        debounce(&rx, Duration::from_millis(40), MAX_WAIT, || {
            reports.set(reports.get() + 1);
        });
        sender.join().unwrap();

        assert_eq!(reports.get(), 2);
    }

    #[test]
    fn signals_closer_than_the_quiet_time_still_report_after_the_maximum_wait() {
        let (tx, rx) = mpsc::channel();
        let sender = thread::spawn(move || {
            for _ in 0..50 {
                tx.send(()).unwrap();
                thread::sleep(Duration::from_millis(10));
            }
        });
        let reports = Cell::new(0);

        debounce(
            &rx,
            Duration::from_millis(100),
            Duration::from_millis(150),
            || reports.set(reports.get() + 1),
        );
        sender.join().unwrap();

        assert!(reports.get() >= 2, "{} reports", reports.get());
    }

    #[test]
    fn without_signals_nothing_is_reported() {
        let (tx, rx) = mpsc::channel::<()>();
        drop(tx);
        let reports = Cell::new(0);

        debounce(&rx, Duration::from_millis(20), MAX_WAIT, || {
            reports.set(reports.get() + 1);
        });

        assert_eq!(reports.get(), 0);
    }
}
