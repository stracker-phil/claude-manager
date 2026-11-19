//! The demo world (ADR 0022): a made-up Claude Code environment in the debug data folder, every part of it under its
//! home folder, which the app shows as `~` (ADR 0042). A home with the Default
//! and a Work profile, managed settings and policy limits, the review-kit plugin, memory notes and two projects,
//! Northwind Notes and acme-api; with one unparsable skill and one broken import for the problems. Seeded on the
//! debug build's first launch; `claude-manager dev seed --yes` starts over.

mod files;
mod generated;
mod servers;
mod sessions;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::claude_paths::{ClaudePaths, DEMO_PROJECTS_DIR, Profile, demo_world_dir};
use crate::store::recents::{Recents, RecentsStore};
use crate::store::settings::SettingsStore;

use self::files::{FILES, MEMORY_NOTES, Place};
use self::sessions::{
    ACME_SESSIONS, DemoSession, NORTHWIND_SESSIONS, logged_at, session_end, session_log,
};

pub use generated::{DEV_PLUGIN_ID, PLUGIN_ID, SWITCHED_OFF_CONNECTOR};
pub use servers::{DemoServer, Transport, USER_SERVERS, project_servers};

/// The demo projects' folder names.
pub const NORTHWIND_DIR: &str = "northwind-notes";
pub const ACME_DIR: &str = "acme-api";
/// A project only the Default profile's `.claude.json` knows, not the recents.
pub const HARBOR_DIR: &str = "harbor-site";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The demo world in a data folder, and where its parts are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoWorld {
    root: PathBuf,
    paths: ClaudePaths,
}

impl DemoWorld {
    pub fn at(config_dir: &Path) -> Self {
        let root = demo_world_dir(config_dir);
        Self {
            paths: ClaudePaths::demo(&root),
            root,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn paths(&self) -> &ClaudePaths {
        &self.paths
    }

    pub fn default_profile(&self) -> Profile {
        self.paths.default_profile()
    }

    pub fn work_profile(&self) -> Profile {
        self.paths.profile(&self.paths.home().join(".claude-work"))
    }

    /// `~/Projects`, where the demo projects live.
    pub fn projects_dir(&self) -> PathBuf {
        self.paths.home().join(DEMO_PROJECTS_DIR)
    }

    pub fn northwind(&self) -> PathBuf {
        self.projects_dir().join(NORTHWIND_DIR)
    }

    pub fn acme(&self) -> PathBuf {
        self.projects_dir().join(ACME_DIR)
    }

    /// A project only the Default profile's `.claude.json` names.
    pub fn harbor(&self) -> PathBuf {
        self.projects_dir().join(HARBOR_DIR)
    }

    /// A profile folder that is no sibling of `~/.claude`; the seed adds it in Settings → Profiles.
    pub fn sandbox_profile(&self) -> Profile {
        self.paths
            .profile(&self.paths.home().join("claude-profiles/sandbox"))
    }

    pub fn plugin_dir(&self) -> PathBuf {
        self.default_profile()
            .plugins_dir()
            .join(generated::plugin_subdir())
    }

    /// The lint-helpers plugin, installed from a folder outside the profile and turned off.
    pub fn dev_plugin_dir(&self) -> PathBuf {
        self.paths.home().join("Developer/lint-helpers")
    }

    pub fn recents(&self) -> Recents {
        Recents {
            projects: vec![self.northwind(), self.acme()],
            profiles: vec![self.work_profile().dir().to_path_buf()],
        }
    }

    fn place(&self, place: Place) -> PathBuf {
        match place {
            Place::DefaultProfile => self.default_profile().dir().to_path_buf(),
            Place::WorkProfile => self.work_profile().dir().to_path_buf(),
            Place::Managed => self.paths.managed().dir().to_path_buf(),
            Place::Plugin => self.plugin_dir(),
            Place::DevPlugin => self.dev_plugin_dir(),
            Place::SandboxProfile => self.sandbox_profile().dir().to_path_buf(),
            Place::Northwind => self.northwind(),
            Place::Acme => self.acme(),
            Place::Harbor => self.harbor(),
        }
    }
}

/// Seeds the world into `config_dir` when it has none yet, with its recents and its added profile folder; the debug
/// build's first launch.
pub fn seed_first_run(config_dir: &Path) {
    let world = DemoWorld::at(config_dir);
    if world.root().exists() {
        return;
    }
    let seeded = seed(config_dir).and_then(|world| {
        RecentsStore::open(config_dir)
            .replace(world.recents())
            .and_then(|_| {
                SettingsStore::open(config_dir).add_profile_dir(world.sandbox_profile().dir())
            })
            .map_err(|e| io::Error::other(e.to_string()))
    });
    // Runs before the app starts its logger.
    match seeded {
        Ok(_) => eprintln!("Seeded the demo world in the new debug data folder"),
        Err(e) => eprintln!("Couldn't seed the demo world: {e}"),
    }
}

/// Replaces the demo world in `config_dir` with a fresh one. The app's own stores are left to the caller.
pub fn seed(config_dir: &Path) -> io::Result<DemoWorld> {
    let world = DemoWorld::at(config_dir);
    match fs::remove_dir_all(world.root()) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    for (place, relative, content) in FILES {
        let path = world.place(*place).join(relative);
        write(&path, content)?;
        if relative.ends_with(".sh") {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        }
    }
    for (project, name) in [(world.northwind(), NORTHWIND_DIR), (world.acme(), ACME_DIR)] {
        write(
            &project.join(".mcp.json"),
            &generated::project_mcp_json(project_servers(name)),
        )?;
    }
    write_json(
        &world.default_profile().global_config(),
        &generated::default_global_config(&world),
    )?;
    write_json(
        &world.work_profile().global_config(),
        &generated::work_global_config(),
    )?;
    write_json(
        &world.default_profile().installed_plugins(),
        &generated::installed_plugins(&world),
    )?;
    write_json(
        &world.default_profile().known_marketplaces(),
        &generated::known_marketplaces(&world),
    )?;
    write_memory(&world)?;
    write_sessions(&world, &world.northwind(), NORTHWIND_SESSIONS)?;
    write_sessions(&world, &world.acme(), ACME_SESSIONS)?;
    Ok(world)
}

/// The session logs of `project` on the Default profile, each dated by its last entry.
fn write_sessions(world: &DemoWorld, project: &Path, sessions: &[DemoSession]) -> io::Result<()> {
    let dir = world.default_profile().project_dir(project);
    let cwd = project.to_string_lossy();
    for session in sessions {
        let log = session_log(session, &cwd, logged_at());
        let path = dir.join(format!("{}.jsonl", session.id));
        write(&path, &log)?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(session_end(&log, session, SystemTime::now()))?;
    }
    Ok(())
}

fn write_memory(world: &DemoWorld) -> io::Result<()> {
    let dir = world.default_profile().memory_dir(&world.northwind());
    let now = SystemTime::now();
    for (name, content, age_days) in MEMORY_NOTES {
        let path = dir.join(name);
        write(&path, content)?;
        let modified = now.checked_sub(DAY * *age_days as u32).unwrap_or(now);
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(modified)?;
    }
    Ok(())
}

fn write(path: &Path, content: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, content)
}

fn write_json(path: &Path, value: &serde_json::Value) -> io::Result<()> {
    let mut text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    text.push('\n');
    write(path, &text)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use chrono::Local;

    use crate::cost::{Budget, Category, ContentKind, estimate};
    use crate::sessions::transcript::{self, TranscriptEntry};
    use crate::sessions::turns::TurnBlock;
    use crate::sessions::view::{session_detail, session_list};
    use crate::sessions::{LISTED_LOGS, LogCache, find_log, read_log, session_id, session_logs};
    use crate::test_support::temp_config_dir;

    fn seeded() -> (tempfile::TempDir, DemoWorld) {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        (dir, world)
    }

    fn json_at(path: &Path) -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
    }

    /// Every file under `root` by relative path, with its content.
    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(root, &path, into);
                } else {
                    let relative = path.strip_prefix(root).unwrap().to_path_buf();
                    into.insert(relative, fs::read(&path).unwrap());
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(root, root, &mut files);
        files
    }

    fn hosts_in(text: &str) -> Vec<String> {
        ["http://", "https://"]
            .iter()
            .flat_map(|scheme| text.split(scheme).skip(1))
            .map(|rest| {
                rest.chars()
                    .take_while(|c| !matches!(c, '/' | '"' | '\'' | ')' | '>' | ':' | '?' | '#'))
                    .take_while(|c| !c.is_whitespace())
                    .collect()
            })
            .collect()
    }

    fn embedded_texts() -> Vec<&'static str> {
        FILES
            .iter()
            .map(|(_, _, content)| *content)
            .chain(MEMORY_NOTES.iter().map(|(_, content, _)| *content))
            .collect()
    }

    #[test]
    fn every_place_gets_its_files_with_their_content() {
        let (_dir, world) = seeded();

        for (place, relative, content) in FILES {
            let path = world.place(*place).join(relative);
            assert_eq!(
                fs::read_to_string(&path).unwrap_or_default(),
                *content,
                "{}",
                path.display()
            );
        }
    }

    fn seeded_log(world: &DemoWorld, project: &Path, session: &DemoSession) -> PathBuf {
        world
            .default_profile()
            .project_dir(project)
            .join(format!("{}.jsonl", session.id))
    }

    #[test]
    fn every_demo_session_is_a_log_in_its_projects_folder_that_reads_back_as_written() {
        let (_dir, world) = seeded();
        let cache = LogCache::default();

        for (project, sessions) in [
            (world.northwind(), NORTHWIND_SESSIONS),
            (world.acme(), ACME_SESSIONS),
        ] {
            for session in sessions {
                let log = cache
                    .summary(&seeded_log(&world, &project, session))
                    .unwrap();

                assert_eq!(log.title.as_deref(), Some(session.title), "{}", session.id);
                assert_eq!(log.first_prompt.as_deref(), Some(session.turns[0].prompt));
                assert_eq!(log.model.as_deref(), Some(session.model));
                assert_eq!(log.branch.as_deref(), Some(session.branch));
                assert_eq!(log.prompts as usize, session.turns.len(), "{}", session.id);
                assert_eq!(
                    log.compactions,
                    u32::from(session.compacted.is_some()),
                    "{}",
                    session.id
                );
            }
        }
    }

    #[test]
    fn the_flaky_test_session_peaked_above_200k_before_it_compacted() {
        let (_dir, world) = seeded();
        let session = &NORTHWIND_SESSIONS[1];

        let log = LogCache::default()
            .summary(&seeded_log(&world, &world.northwind(), session))
            .unwrap();

        assert_eq!(log.peak_tokens, 236_000);
        assert_eq!(log.compactions, 1);
    }

    #[test]
    fn the_sessions_are_dated_by_their_last_entry_and_listed_newest_first() {
        let (_dir, world) = seeded();
        let modified = |session: &DemoSession| {
            fs::metadata(seeded_log(&world, &world.northwind(), session))
                .unwrap()
                .modified()
                .unwrap()
        };

        let dates: Vec<SystemTime> = NORTHWIND_SESSIONS.iter().map(modified).collect();

        assert!(dates.windows(2).all(|pair| pair[0] > pair[1]), "{dates:?}");
        assert!(dates[0] < SystemTime::now());
    }

    #[test]
    fn observing_demo_northwind_gives_opus_the_large_window_and_a_start() {
        let (_dir, world) = seeded();

        let observed = LogCache::default()
            .observe(&world.default_profile(), Some(&world.northwind()))
            .unwrap();

        assert_eq!(observed.model, "claude-opus-5-5");
        assert!(observed.large_window);
        let first = NORTHWIND_SESSIONS[0].turns[0].prompt;
        assert_eq!(
            observed.start_tokens,
            Some(27_000 - estimate(first, ContentKind::Prose))
        );
        let latest = LogCache::default()
            .summary(&seeded_log(
                &world,
                &world.northwind(),
                &NORTHWIND_SESSIONS[0],
            ))
            .unwrap();
        assert!(latest.listed_tokens > 0);
        assert_eq!(
            observed.core_tokens,
            Some(27_000 - latest.prompt_tokens - latest.listed_tokens)
        );
    }

    #[test]
    fn the_demo_logs_attachments_list_instructions_and_skills_but_no_agent_names() {
        let (_dir, world) = seeded();

        let log = LogCache::default()
            .summary(&seeded_log(
                &world,
                &world.northwind(),
                &NORTHWIND_SESSIONS[0],
            ))
            .unwrap();

        let listed = transcript::read(
            read_log(&seeded_log(
                &world,
                &world.northwind(),
                &NORTHWIND_SESSIONS[0],
            ))
            .unwrap()
            .lines(),
        )
        .start;
        assert_eq!(
            listed
                .tokens
                .iter()
                .map(|(category, _)| *category)
                .collect::<Vec<_>>(),
            [Category::Skills, Category::ContextFiles]
        );
        assert_eq!(log.listed_tokens, listed.total());
    }

    #[test]
    fn demo_northwinds_sessions_are_listed_newest_first_with_their_titles() {
        let (_dir, world) = seeded();
        let profile = world.default_profile();
        let cache = LogCache::default();

        let paths = session_logs(&profile, Some(&world.northwind()), LISTED_LOGS);
        let ids: Vec<String> = paths.iter().filter_map(|path| session_id(path)).collect();
        let logs: Vec<(String, std::sync::Arc<crate::sessions::SessionLog>)> = ids
            .iter()
            .cloned()
            .zip(paths.iter().map(|path| cache.summary(path).unwrap()))
            .collect();
        let borrowed: Vec<(String, &crate::sessions::SessionLog)> = logs
            .iter()
            .map(|(id, log)| (id.clone(), log.as_ref()))
            .collect();

        let list = session_list(&borrowed, 30, Local::now());

        assert_eq!(
            ids,
            NORTHWIND_SESSIONS
                .iter()
                .map(|session| session.id)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            list.rows
                .iter()
                .map(|row| row.title.as_str())
                .collect::<Vec<_>>(),
            [
                "Draft the 2.4 release notes",
                "Fix the flaky sync test",
                "Rename the export command"
            ]
        );
        assert_eq!(list.rows[1].amount, "27k → 236k");
        assert_eq!(list.rows[1].note, "Compacted once · fix/sync-test");
    }

    #[test]
    fn the_flaky_test_session_detail_shows_its_compaction_and_a_1m_panel() {
        let (_dir, world) = seeded();
        let profile = world.default_profile();
        let session = &NORTHWIND_SESSIONS[1];
        let path = find_log(&profile, Some(&world.northwind()), session.id).unwrap();
        let log = LogCache::default().summary(&path).unwrap();
        let text = read_log(&path).unwrap();

        let detail = session_detail(
            session.id,
            &log,
            transcript::read(text.lines()),
            false,
            30,
            &Budget::from(16_000),
            Local::now(),
        );

        assert!(detail.turns.contains(&TurnBlock::Compaction {
            amount: "236k".into()
        }));
        assert!(detail.turns.iter().any(|block| matches!(
            block,
            TurnBlock::Turn(turn) if turn.steps.contains(&TranscriptEntry::Tool {
                name: "Grep".into(),
                summary: "setTimeout".into(),
                result: "src/sync/queue.ts:42: setTimeout(flush, 50)".into()
            })
        )));
        assert_eq!(detail.panel.bars[0].label, "1M context");
        assert_eq!(
            detail.panel.window_note,
            "This session held more than 200k tokens, so it ran with the 1M window."
        );
        assert_eq!(
            detail.panel.model_line,
            "Model: claude-opus-5-5 · this session"
        );
        assert_eq!(
            detail
                .start
                .iter()
                .map(|row| row.category)
                .collect::<Vec<_>>(),
            [Category::Core, Category::ContextFiles, Category::Skills]
        );
    }

    #[test]
    fn observing_demo_acme_gives_sonnet_on_the_default_window() {
        let (_dir, world) = seeded();

        let observed = LogCache::default()
            .observe(&world.default_profile(), Some(&world.acme()))
            .unwrap();

        assert_eq!(observed.model, "claude-sonnet-5-5");
        assert!(!observed.large_window);
        assert!(observed.start_tokens.is_some());
    }

    #[test]
    fn the_places_sit_in_the_world_the_paths_describe() {
        let dir = temp_config_dir();
        let world = DemoWorld::at(dir.path());
        let root = dir.path().join("demo-world");

        assert_eq!(world.root(), root);
        assert_eq!(world.paths().home(), root.join("home"));
        assert_eq!(world.default_profile().dir(), root.join("home/.claude"));
        assert_eq!(world.work_profile().dir(), root.join("home/.claude-work"));
        assert_eq!(world.projects_dir(), root.join("home/Projects"));
        assert_eq!(
            world.northwind(),
            root.join("home/Projects/northwind-notes")
        );
        assert_eq!(world.acme(), root.join("home/Projects/acme-api"));
        assert_eq!(world.harbor(), root.join("home/Projects/harbor-site"));
        assert_eq!(
            world.dev_plugin_dir(),
            root.join("home/Developer/lint-helpers")
        );
        assert_eq!(
            world.paths().managed().dir(),
            root.join("home/Library/Application Support/ClaudeCode")
        );
    }

    #[test]
    fn every_seeded_file_sits_under_the_home() {
        let (_dir, world) = seeded();

        let files = snapshot(world.root());

        assert!(!files.is_empty());
        for relative in files.keys() {
            assert!(
                relative.starts_with("home"),
                "{} is outside the home",
                relative.display()
            );
        }
    }

    #[test]
    fn the_seeded_memory_folder_is_named_from_the_worlds_root() {
        let (_dir, world) = seeded();

        assert_eq!(
            world.default_profile().memory_dir(&world.northwind()),
            world
                .default_profile()
                .dir()
                .join("projects/-home-Projects-northwind-notes/memory")
        );
        assert!(
            world
                .default_profile()
                .dir()
                .join("projects/-home-Projects-northwind-notes/memory/MEMORY.md")
                .is_file()
        );
    }

    #[test]
    fn paths_in_the_demo_world_are_shown_starting_with_a_tilde() {
        let dir = temp_config_dir();
        let world = DemoWorld::at(dir.path());
        let home = world.paths().home();

        for (path, expected) in [
            (world.northwind(), "~/Projects/northwind-notes"),
            (world.dev_plugin_dir(), "~/Developer/lint-helpers"),
            (
                world.paths().managed().dir().to_path_buf(),
                "~/Library/Application Support/ClaudeCode",
            ),
            (world.default_profile().dir().to_path_buf(), "~/.claude"),
        ] {
            assert_eq!(
                crate::claude_paths::tildify(home, &path),
                expected,
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn the_unparsable_skill_and_the_broken_import_line_are_seeded() {
        let (_dir, world) = seeded();

        let broken = world
            .default_profile()
            .skills_dir()
            .join("sql-helper/SKILL.md");
        assert!(
            fs::read_to_string(broken)
                .unwrap()
                .contains("unparsable on purpose")
        );
        let claude_md = fs::read_to_string(world.northwind().join("CLAUDE.md")).unwrap();
        assert!(claude_md.lines().any(|l| l == "@docs/missing-glossary.md"));
        assert!(!world.northwind().join("docs/missing-glossary.md").exists());
        assert!(world.northwind().join("docs/architecture.md").is_file());
    }

    #[test]
    fn the_default_profile_has_a_policy_limits_file_that_allows_and_blocks_features() {
        let (_dir, world) = seeded();

        let limits = json_at(&world.default_profile().dir().join("policy-limits.json"));

        let restrictions = limits["restrictions"].as_object().unwrap();
        assert_eq!(restrictions.len(), 5);
        let allowed: Vec<bool> = restrictions
            .values()
            .map(|restriction| restriction["allowed"].as_bool().unwrap())
            .collect();
        assert!(allowed.contains(&true) && allowed.contains(&false));
    }

    #[test]
    fn the_projects_mcp_json_files_list_their_servers() {
        let (_dir, world) = seeded();

        let northwind = fs::read_to_string(world.northwind().join(".mcp.json")).unwrap();
        assert_eq!(
            northwind,
            "{\n  \"mcpServers\": {\n    \"notes-index\": { \"command\": \"node\", \"args\": [\"tools/notes-index.js\"] }\n  }\n}\n"
        );
        let acme = json_at(&world.acme().join(".mcp.json"));
        assert_eq!(
            acme,
            serde_json::json!({
                "mcpServers": {
                    "acme-db": {
                        "command": "npx",
                        "args": ["-y", "@example/postgres-mcp", "postgres://localhost/acme"]
                    },
                    "api-docs": { "type": "http", "url": "https://docs.example.com/mcp" }
                }
            })
        );
    }

    #[test]
    fn exactly_the_shell_scripts_are_executable() {
        let (_dir, world) = seeded();

        let mut scripts = Vec::new();
        for (place, relative, _) in FILES {
            let path = world.place(*place).join(relative);
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            if relative.ends_with(".sh") {
                assert_eq!(mode, 0o755, "{}", path.display());
                scripts.push(*relative);
            } else {
                assert_eq!(mode & 0o111, 0, "{}", path.display());
            }
        }
        assert!(scripts.contains(&"skills/release-notes/scripts/collect.sh"));
    }

    #[test]
    fn one_memory_note_is_older_than_sixty_days_and_the_others_are_recent() {
        let (_dir, world) = seeded();
        let dir = world.default_profile().memory_dir(&world.northwind());
        let now = SystemTime::now();

        let mut stale = Vec::new();
        let mut recent = Vec::new();
        for (name, _, _) in MEMORY_NOTES {
            let modified = fs::metadata(dir.join(name)).unwrap().modified().unwrap();
            let age = now.duration_since(modified).unwrap();
            if age > DAY * 60 {
                stale.push(*name);
            } else {
                recent.push(*name);
            }
        }

        assert_eq!(stale, ["deploy-steps.md"]);
        assert_eq!(recent, ["MEMORY.md", "test-database.md"]);
    }

    #[test]
    fn the_default_profiles_claude_json_names_the_known_projects_including_one_whose_folder_is_gone()
     {
        let (_dir, world) = seeded();

        let config = json_at(&world.default_profile().global_config());

        let projects = config["projects"].as_object().unwrap();
        let mut keys: Vec<&str> = projects.keys().map(String::as_str).collect();
        keys.sort();
        let mut expected = [
            world.northwind(),
            world.acme(),
            world.harbor(),
            world.projects_dir().join("retired-prototype"),
        ]
        .map(|path| path.to_string_lossy().into_owned());
        expected.sort();
        assert_eq!(keys, expected);
        let acme = world.acme().to_string_lossy().into_owned();
        assert!(projects[&acme]["mcpServers"]["scratch-db"].is_object());
        assert!(world.harbor().is_dir());
        assert!(!world.projects_dir().join("retired-prototype").exists());
    }

    #[test]
    fn the_default_profiles_claude_json_turns_chrome_on_and_records_when_each_project_started() {
        let (_dir, world) = seeded();

        let config = json_at(&world.default_profile().global_config());

        assert_eq!(config["claudeInChromeDefaultEnabled"], true);
        let started = |path: PathBuf| {
            let key = path.to_string_lossy().into_owned();
            config["projects"][&key]["lastStartTime"].as_i64()
        };
        assert_eq!(started(world.harbor()), Some(1_793_000_000_000));
        assert_eq!(started(world.northwind()), Some(1_792_000_000_000));
        assert_eq!(started(world.acme()), Some(1_791_000_000_000));
    }

    #[test]
    fn acme_api_switches_one_connector_off_in_the_claude_json() {
        let (_dir, world) = seeded();

        let config = json_at(&world.default_profile().global_config());

        let acme = world.acme().to_string_lossy().into_owned();
        assert_eq!(
            config["projects"][&acme]["disabledMcpServers"],
            serde_json::json!([SWITCHED_OFF_CONNECTOR])
        );
    }

    #[test]
    fn both_demo_plugins_are_installed_one_inside_the_profile_and_one_outside() {
        let (_dir, world) = seeded();

        let installed = json_at(&world.default_profile().installed_plugins());

        let plugins = installed["plugins"].as_object().unwrap();
        let mut ids: Vec<&str> = plugins.keys().map(String::as_str).collect();
        ids.sort();
        assert_eq!(ids, [DEV_PLUGIN_ID, PLUGIN_ID]);
        assert_eq!(
            plugins[DEV_PLUGIN_ID][0]["installPath"],
            world.dev_plugin_dir().to_string_lossy().into_owned()
        );
        assert!(
            !world
                .dev_plugin_dir()
                .starts_with(world.default_profile().dir())
        );
        assert!(
            world
                .dev_plugin_dir()
                .join(".claude-plugin/plugin.json")
                .is_file()
        );
    }

    #[test]
    fn the_known_marketplaces_file_says_where_example_tools_comes_from() {
        let (_dir, world) = seeded();

        let known = json_at(&world.default_profile().known_marketplaces());

        assert_eq!(
            known["example-tools"]["source"],
            serde_json::json!({ "source": "github", "repo": "example/claude-tools" })
        );
    }

    #[test]
    fn the_sandbox_profile_and_harbor_site_are_seeded_with_their_files() {
        let (_dir, world) = seeded();

        assert_eq!(
            world.sandbox_profile().dir(),
            world.root().join("home/claude-profiles/sandbox")
        );
        assert!(world.sandbox_profile().dir().join("CLAUDE.md").is_file());
        assert!(
            world
                .sandbox_profile()
                .dir()
                .join("settings.json")
                .is_file()
        );
        assert!(world.harbor().join("CLAUDE.md").is_file());
    }

    #[test]
    fn the_work_profile_keeps_its_claude_json_inside_its_folder() {
        let (_dir, world) = seeded();

        let path = world.work_profile().dir().join(".claude.json");

        assert_eq!(world.work_profile().global_config(), path);
        assert_eq!(json_at(&path), generated::work_global_config());
    }

    #[test]
    fn the_installed_plugin_points_at_the_plugin_folder_that_holds_its_files() {
        let (_dir, world) = seeded();

        let installed = json_at(&world.default_profile().installed_plugins());

        let entry = &installed["plugins"][PLUGIN_ID][0];
        let plugin_dir = world.plugin_dir().to_string_lossy().into_owned();
        assert_eq!(entry["installPath"], plugin_dir);
        assert!(
            world
                .plugin_dir()
                .join(".claude-plugin/plugin.json")
                .is_file()
        );
        assert!(
            world
                .plugin_dir()
                .join("skills/pr-checklist/SKILL.md")
                .is_file()
        );
    }

    #[test]
    fn reseeding_gives_the_same_files() {
        let (dir, world) = seeded();
        let first = snapshot(world.root());

        seed(dir.path()).unwrap();

        assert_eq!(snapshot(world.root()), first);
    }

    #[test]
    fn reseeding_removes_stray_files_and_folders() {
        let (dir, world) = seeded();
        let expected = snapshot(world.root());
        let stray_in_profile = world.default_profile().dir().join("rules/stray.md");
        let stray_folder = world.root().join("leftover/deep");
        fs::write(&stray_in_profile, "x").unwrap();
        fs::create_dir_all(&stray_folder).unwrap();
        fs::write(stray_folder.join("a.txt"), "x").unwrap();

        seed(dir.path()).unwrap();

        assert!(!stray_in_profile.exists());
        assert!(!world.root().join("leftover").exists());
        assert_eq!(snapshot(world.root()), expected);
    }

    #[test]
    fn the_first_run_seeds_the_world_and_its_recents_in_a_fresh_folder() {
        let dir = temp_config_dir();

        seed_first_run(dir.path());

        let world = DemoWorld::at(dir.path());
        assert!(world.northwind().join("CLAUDE.md").is_file());
        assert_eq!(RecentsStore::open(dir.path()).get(), world.recents());
        assert_eq!(
            SettingsStore::open(dir.path()).extra_profile_dirs(),
            vec![world.sandbox_profile().dir().to_path_buf()]
        );
        assert_eq!(
            world.recents(),
            Recents {
                projects: vec![world.northwind(), world.acme()],
                profiles: vec![world.work_profile().dir().to_path_buf()],
            }
        );
    }

    #[test]
    fn the_first_run_leaves_an_existing_world_alone() {
        let dir = temp_config_dir();
        let world = DemoWorld::at(dir.path());
        fs::create_dir_all(world.root()).unwrap();
        fs::write(world.root().join("mine.txt"), "keep").unwrap();

        seed_first_run(dir.path());

        let expected: BTreeMap<PathBuf, Vec<u8>> =
            [(PathBuf::from("mine.txt"), b"keep".to_vec())].into();
        assert_eq!(snapshot(world.root()), expected);
        assert_eq!(RecentsStore::open(dir.path()).get(), Recents::default());
    }

    #[test]
    fn the_demo_data_links_only_to_example_hosts() {
        let (_dir, world) = seeded();
        let mut texts: Vec<String> = embedded_texts().into_iter().map(String::from).collect();
        texts.push(generated::default_global_config(&world).to_string());
        texts.push(generated::work_global_config().to_string());
        texts.push(generated::installed_plugins(&world).to_string());
        for name in [NORTHWIND_DIR, ACME_DIR] {
            texts.push(generated::project_mcp_json(project_servers(name)));
        }

        let hosts: Vec<String> = texts.iter().flat_map(|text| hosts_in(text)).collect();

        assert!(!hosts.is_empty());
        for host in hosts {
            assert!(
                host == "example.com" || host.ends_with(".example.com"),
                "{host}"
            );
        }
    }

    #[test]
    fn the_embedded_demo_files_name_no_path_under_a_users_home() {
        for text in embedded_texts() {
            assert!(!text.contains("/Users/"), "{text}");
        }
        assert!(
            !generated::work_global_config()
                .to_string()
                .contains("/Users/")
        );
    }
}
