//! The demo world (ADR 0022): a made-up Claude Code environment in the debug data folder. A home with the Default
//! and a Work profile, managed settings, the review-kit plugin, memory notes and two projects, Northwind Notes
//! and acme-api; with one unparsable skill and one broken import for the problems. Seeded on the debug build's
//! first launch; `claude-manager dev seed --yes` starts over.

mod files;
mod generated;
mod servers;

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::claude_paths::{ClaudePaths, Profile, demo_world_dir};
use crate::store::recents::{Recents, RecentsStore};

use self::files::{FILES, MEMORY_NOTES, Place};

pub use generated::PLUGIN_ID;
pub use servers::{DemoServer, Transport, USER_SERVERS, project_servers};

/// The demo projects' folder names.
pub const NORTHWIND_DIR: &str = "northwind-notes";
pub const ACME_DIR: &str = "acme-api";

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
            paths: ClaudePaths::in_world(&root),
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

    pub fn northwind(&self) -> PathBuf {
        self.root.join("projects").join(NORTHWIND_DIR)
    }

    pub fn acme(&self) -> PathBuf {
        self.root.join("projects").join(ACME_DIR)
    }

    pub fn plugin_dir(&self) -> PathBuf {
        self.default_profile()
            .plugins_dir()
            .join(generated::plugin_subdir())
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
            Place::Northwind => self.northwind(),
            Place::Acme => self.acme(),
        }
    }
}

/// Seeds the world into `config_dir` when it has none yet, with its recents; the debug build's first launch.
pub fn seed_first_run(config_dir: &Path) {
    let world = DemoWorld::at(config_dir);
    if world.root().exists() {
        return;
    }
    let seeded = seed(config_dir).and_then(|world| {
        RecentsStore::open(config_dir)
            .replace(world.recents())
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
    write_memory(&world)?;
    Ok(world)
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

    #[test]
    fn the_places_sit_in_the_world_the_paths_describe() {
        let dir = temp_config_dir();
        let world = DemoWorld::at(dir.path());
        let root = dir.path().join("demo-world");

        assert_eq!(world.root(), root);
        assert_eq!(world.paths().home(), root.join("home"));
        assert_eq!(world.default_profile().dir(), root.join("home/.claude"));
        assert_eq!(world.work_profile().dir(), root.join("home/.claude-work"));
        assert_eq!(world.northwind(), root.join("projects/northwind-notes"));
        assert_eq!(world.acme(), root.join("projects/acme-api"));
        assert_eq!(world.paths().managed().dir(), root.join("managed"));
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
    fn the_default_profiles_claude_json_names_both_project_paths() {
        let (_dir, world) = seeded();

        let config = json_at(&world.default_profile().global_config());

        let projects = config["projects"].as_object().unwrap();
        let mut keys: Vec<&str> = projects.keys().map(String::as_str).collect();
        keys.sort();
        let mut expected = [
            world.northwind().to_string_lossy().into_owned(),
            world.acme().to_string_lossy().into_owned(),
        ];
        expected.sort();
        assert_eq!(keys, expected);
        let acme = world.acme().to_string_lossy().into_owned();
        assert!(projects[&acme]["mcpServers"]["scratch-db"].is_object());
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
