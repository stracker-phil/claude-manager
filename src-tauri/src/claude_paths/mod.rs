//! Every place Claude Code keeps its files, in one module: the home with its profiles (`~/.claude` or another
//! `CLAUDE_CONFIG_DIR`), managed settings, project files and plugin folders. Release builds use the real places;
//! debug builds point into the demo world in their own data folder (ADR 0022) unless
//! `CLAUDE_MANAGER_REAL_CLAUDE=1`, which reads the real places read-only.

mod item_dirs;
mod profile;
mod project;

use std::path::{Path, PathBuf};

pub use item_dirs::{ItemDirs, PluginPaths};
pub use profile::Profile;
pub use project::{ManagedPaths, ProjectPaths};

/// Where macOS keeps the managed settings an administrator deploys.
const MANAGED_DIR: &str = "/Library/Application Support/ClaudeCode";
/// The demo world's folder in the debug data folder.
const DEMO_WORLD_DIR: &str = "demo-world";

/// The roots everything else is found from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaudePaths {
    home: PathBuf,
    managed: PathBuf,
    read_only: bool,
    /// Where the search for CLAUDE.md files in a project's parent folders stops: a made-up world's root, so
    /// it never reaches the real home folder.
    ceiling: Option<PathBuf>,
}

impl ClaudePaths {
    /// The real places under `home`.
    pub fn real(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            managed: PathBuf::from(MANAGED_DIR),
            read_only: false,
            ceiling: None,
        }
    }

    /// A made-up world under `root`: `home/` stands in for the home folder, `managed/` for the managed settings.
    pub fn in_world(root: &Path) -> Self {
        Self {
            home: root.join("home"),
            managed: root.join("managed"),
            read_only: false,
            ceiling: Some(root.to_path_buf()),
        }
    }

    /// The places this build reads: the real ones in release builds; in debug builds the demo world in
    /// `config_dir`, or the real ones read-only when `real_claude` (`CLAUDE_MANAGER_REAL_CLAUDE=1`).
    pub fn for_build(config_dir: &Path, home: &Path, real_claude: bool) -> Self {
        if !cfg!(debug_assertions) {
            return Self::real(home);
        }
        if real_claude {
            Self {
                read_only: true,
                ..Self::real(home)
            }
        } else {
            Self::in_world(&demo_world_dir(config_dir))
        }
    }

    /// Nothing here may be written: the debug build reading the real places.
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The root of a made-up world (the demo world in debug builds); `None` for the real places.
    pub fn world_root(&self) -> Option<&Path> {
        self.ceiling.as_deref()
    }

    /// `~/.claude`, the profile Claude Code uses without `CLAUDE_CONFIG_DIR`.
    pub fn default_profile(&self) -> Profile {
        Profile::new(&self.home, self.home.join(".claude"))
    }

    /// The profile in `dir`; the default one when `dir` is `~/.claude`.
    pub fn profile(&self, dir: &Path) -> Profile {
        Profile::new(&self.home, dir.to_path_buf())
    }

    pub fn managed(&self) -> ManagedPaths {
        ManagedPaths::new(self.managed.clone())
    }

    pub fn project(&self, root: &Path) -> ProjectPaths {
        ProjectPaths::new(root.to_path_buf(), self.ceiling.clone())
    }

    /// Folders the app only reads: the managed settings, and each profile's plugins and synced skills.
    pub fn read_only_roots(&self, profiles: &[Profile]) -> Vec<PathBuf> {
        std::iter::once(self.managed.clone())
            .chain(
                profiles
                    .iter()
                    .flat_map(|profile| [profile.plugins_dir(), profile.synced_skills_dir()]),
            )
            .collect()
    }
}

/// The debug build's demo world inside its data folder.
pub fn demo_world_dir(config_dir: &Path) -> PathBuf {
    config_dir.join(DEMO_WORLD_DIR)
}

/// A project folder as Claude Code names it under `projects/`: every character other than an ASCII letter or
/// digit becomes `-` (`/Users/a/my.app` → `-Users-a-my-app`).
pub fn encode_project(root: &Path) -> String {
    root.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/home/demo";

    fn real() -> ClaudePaths {
        ClaudePaths::real(Path::new(HOME))
    }

    fn p(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_debug_build_points_into_the_demo_world_under_the_data_folder() {
        let paths = ClaudePaths::for_build(Path::new("/data/cm"), Path::new(HOME), false);

        assert_eq!(paths.home(), Path::new("/data/cm/demo-world/home"));
        assert_eq!(
            paths.managed().dir(),
            Path::new("/data/cm/demo-world/managed")
        );
        assert_eq!(
            paths.default_profile().dir(),
            Path::new("/data/cm/demo-world/home/.claude")
        );
        assert!(!paths.read_only());
        assert_eq!(
            demo_world_dir(Path::new("/data/cm")),
            p("/data/cm/demo-world")
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    fn real_claude_in_a_debug_build_reads_the_real_places_read_only() {
        let paths = ClaudePaths::for_build(Path::new("/data/cm"), Path::new(HOME), true);

        assert_eq!(paths.home(), Path::new(HOME));
        assert_eq!(paths.managed().dir(), Path::new(MANAGED_DIR));
        assert_eq!(
            paths.default_profile().dir(),
            Path::new("/home/demo/.claude")
        );
        assert!(paths.read_only());
    }

    #[test]
    fn the_real_places_are_writable_and_use_the_system_managed_folder() {
        let paths = real();

        assert_eq!(paths.home(), Path::new(HOME));
        assert_eq!(
            paths.managed().dir(),
            Path::new("/Library/Application Support/ClaudeCode")
        );
        assert!(!paths.read_only());
    }

    #[test]
    fn a_world_keeps_home_and_managed_settings_under_its_root() {
        let paths = ClaudePaths::in_world(Path::new("/w"));

        assert_eq!(paths.home(), Path::new("/w/home"));
        assert_eq!(paths.managed().dir(), Path::new("/w/managed"));
    }

    #[test]
    fn the_default_profile_is_dot_claude_and_keeps_its_config_in_the_home_folder() {
        let profile = real().default_profile();

        assert_eq!(profile.dir(), Path::new("/home/demo/.claude"));
        assert!(profile.is_default());
        assert_eq!(profile.config_dir_env(), None);
        assert_eq!(profile.global_config(), p("/home/demo/.claude.json"));
    }

    #[test]
    fn dot_claude_given_as_a_directory_is_the_default_profile() {
        let profile = real().profile(Path::new("/home/demo/.claude"));

        assert!(profile.is_default());
        assert_eq!(profile, real().default_profile());
    }

    #[test]
    fn another_profile_keeps_its_config_inside_its_folder_and_sets_the_config_dir_env() {
        let profile = real().profile(Path::new("/home/demo/.claude-work"));

        assert!(!profile.is_default());
        assert_eq!(
            profile.config_dir_env(),
            Some(Path::new("/home/demo/.claude-work"))
        );
        assert_eq!(
            profile.global_config(),
            p("/home/demo/.claude-work/.claude.json")
        );
    }

    #[test]
    fn a_profile_names_its_files_and_folders_inside_its_directory() {
        let profile = real().profile(Path::new("/p"));

        for (actual, expected) in [
            (profile.claude_md(), "/p/CLAUDE.md"),
            (profile.settings(), "/p/settings.json"),
            (profile.rules_dir(), "/p/rules"),
            (profile.skills_dir(), "/p/skills"),
            (profile.agents_dir(), "/p/agents"),
            (profile.commands_dir(), "/p/commands"),
            (profile.output_styles_dir(), "/p/output-styles"),
            (profile.plugins_dir(), "/p/plugins"),
            (
                profile.installed_plugins(),
                "/p/plugins/installed_plugins.json",
            ),
            (profile.projects_dir(), "/p/projects"),
        ] {
            assert_eq!(actual, p(expected));
        }
    }

    #[test]
    fn a_profile_names_its_synced_and_organization_files() {
        let profile = real().profile(Path::new("/p"));

        for (actual, expected) in [
            (profile.synced_skills_dir(), "/p/skills/synced"),
            (profile.synced_plugins_dir(), "/p/plugins/synced"),
            (profile.remote_settings(), "/p/remote-settings.json"),
            (profile.policy_limits(), "/p/policy-limits.json"),
        ] {
            assert_eq!(actual, p(expected));
        }
    }

    #[test]
    fn item_folders_sit_inside_the_folder_they_are_made_for() {
        let profile = real().profile(Path::new("/p"));
        let plugin = PluginPaths::new(Path::new("/plugins/demo"));

        assert_eq!(profile.item_dirs(), ItemDirs::in_dir(Path::new("/p")));
        assert_eq!(
            plugin.item_dirs(),
            ItemDirs::in_dir(Path::new("/plugins/demo"))
        );
        assert_eq!(
            ItemDirs::in_dir(Path::new("/x")),
            ItemDirs {
                rules: p("/x/rules"),
                skills: p("/x/skills"),
                agents: p("/x/agents"),
                commands: p("/x/commands"),
                output_styles: p("/x/output-styles"),
            }
        );
        assert_eq!(plugin.root(), Path::new("/plugins/demo"));
        assert_eq!(
            plugin.manifest(),
            p("/plugins/demo/.claude-plugin/plugin.json")
        );
        assert_eq!(plugin.hooks_json(), p("/plugins/demo/hooks/hooks.json"));
        assert_eq!(plugin.mcp_json(), p("/plugins/demo/.mcp.json"));
    }

    #[test]
    fn memory_lives_under_the_encoded_project_folder_of_the_profile() {
        let profile = real().profile(Path::new("/p"));

        assert_eq!(
            profile.memory_dir(Path::new("/Users/a/my.app")),
            p("/p/projects/-Users-a-my-app/memory")
        );
    }

    #[test]
    fn project_folders_are_encoded_like_claude_code_does() {
        for (root, expected) in [
            ("/Users/a/my.app", "-Users-a-my-app"),
            ("/work/api_v2", "-work-api-v2"),
            ("/work/My Project (new)", "-work-My-Project--new-"),
            ("/work/Café", "-work-Caf-"),
            ("/", "-"),
        ] {
            assert_eq!(encode_project(Path::new(root)), expected, "{root}");
        }
    }

    #[test]
    fn a_project_names_its_claude_files_and_folders() {
        let paths = real();
        let project = paths.project(Path::new("/w/app"));

        assert_eq!(project.root(), Path::new("/w/app"));
        for (actual, expected) in [
            (project.claude_md(), "/w/app/CLAUDE.md"),
            (project.dot_claude_md(), "/w/app/.claude/CLAUDE.md"),
            (project.local_claude_md(), "/w/app/CLAUDE.local.md"),
            (project.dot_claude(), "/w/app/.claude"),
            (project.settings(), "/w/app/.claude/settings.json"),
            (
                project.settings_local(),
                "/w/app/.claude/settings.local.json",
            ),
            (project.mcp_json(), "/w/app/.mcp.json"),
            (project.rules_dir(), "/w/app/.claude/rules"),
            (project.skills_dir(), "/w/app/.claude/skills"),
            (project.agents_dir(), "/w/app/.claude/agents"),
            (project.commands_dir(), "/w/app/.claude/commands"),
            (project.output_styles_dir(), "/w/app/.claude/output-styles"),
        ] {
            assert_eq!(actual, p(expected));
        }
    }

    #[test]
    fn managed_settings_name_their_files_inside_the_managed_folder() {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let managed = paths.managed();

        assert_eq!(managed.settings(), p("/w/managed/managed-settings.json"));
        assert_eq!(managed.claude_md(), p("/w/managed/CLAUDE.md"));
        assert_eq!(managed.mcp_json(), p("/w/managed/managed-mcp.json"));
    }

    #[test]
    fn read_only_roots_are_the_managed_folder_and_each_profiles_plugins_and_synced_skills() {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let profiles = [
            paths.default_profile(),
            paths.profile(Path::new("/w/home/.claude-work")),
        ];

        assert_eq!(
            paths.read_only_roots(&profiles),
            vec![
                p("/w/managed"),
                p("/w/home/.claude/plugins"),
                p("/w/home/.claude/skills/synced"),
                p("/w/home/.claude-work/plugins"),
                p("/w/home/.claude-work/skills/synced"),
            ]
        );
        assert_eq!(paths.read_only_roots(&[]), vec![p("/w/managed")]);
    }
}
