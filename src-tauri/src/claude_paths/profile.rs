//! A profile: one Claude Code config folder with its user-level files.

use std::path::{Path, PathBuf};

use super::{ItemDirs, encode_project};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    dir: PathBuf,
    is_default: bool,
    /// Where the default profile keeps `.claude.json`; other profiles keep it inside their folder.
    home: PathBuf,
    /// The root of the made-up world the profile is in; see `encode_project`.
    world_root: Option<PathBuf>,
}

impl Profile {
    pub(super) fn new(home: &Path, dir: PathBuf, world_root: Option<PathBuf>) -> Self {
        Self {
            is_default: dir == home.join(".claude"),
            dir,
            home: home.to_path_buf(),
            world_root,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// `~/.claude`, which Claude Code uses without `CLAUDE_CONFIG_DIR`.
    pub fn is_default(&self) -> bool {
        self.is_default
    }

    /// `CLAUDE_CONFIG_DIR` for a session on this profile; `None` for the default profile.
    pub fn config_dir_env(&self) -> Option<&Path> {
        (!self.is_default).then_some(self.dir.as_path())
    }

    /// `.claude.json`: user and local MCP servers and per-project state.
    pub fn global_config(&self) -> PathBuf {
        if self.is_default {
            self.home.join(".claude.json")
        } else {
            self.dir.join(".claude.json")
        }
    }

    pub fn claude_md(&self) -> PathBuf {
        self.dir.join("CLAUDE.md")
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.join("settings.json")
    }

    pub fn rules_dir(&self) -> PathBuf {
        self.dir.join("rules")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.dir.join("skills")
    }

    pub fn agents_dir(&self) -> PathBuf {
        self.dir.join("agents")
    }

    /// Legacy commands, which Claude Code merges into skills.
    pub fn commands_dir(&self) -> PathBuf {
        self.dir.join("commands")
    }

    pub fn output_styles_dir(&self) -> PathBuf {
        self.dir.join("output-styles")
    }

    /// Installed plugins and marketplaces; read-only for the app.
    pub fn plugins_dir(&self) -> PathBuf {
        self.dir.join("plugins")
    }

    /// The installed plugins and the folder each one lives in.
    pub fn installed_plugins(&self) -> PathBuf {
        self.plugins_dir().join("installed_plugins.json")
    }

    /// The marketplaces plugins were installed from, with where each one comes from.
    /// Claude Code's copies of the installed plugins, by marketplace, name and version.
    pub fn plugin_cache(&self) -> PathBuf {
        self.plugins_dir().join("cache")
    }

    pub fn known_marketplaces(&self) -> PathBuf {
        self.plugins_dir().join("known_marketplaces.json")
    }

    pub fn item_dirs(&self) -> ItemDirs {
        ItemDirs::in_dir(&self.dir)
    }

    /// Skills synced from the claude.ai account, in one folder per origin with a `manifest.json`; read-only.
    pub fn synced_skills_dir(&self) -> PathBuf {
        self.skills_dir().join("synced")
    }

    /// Plugins synced from the claude.ai account: `<origin>/<plugin>/`.
    pub fn synced_plugins_dir(&self) -> PathBuf {
        self.plugins_dir().join("synced")
    }

    /// Settings the organization pushes to this profile from its server.
    pub fn remote_settings(&self) -> PathBuf {
        self.dir.join("remote-settings.json")
    }

    /// Features the organization allows or blocks for this profile.
    pub fn policy_limits(&self) -> PathBuf {
        self.dir.join("policy-limits.json")
    }

    /// One folder per project Claude Code ran in, named by `encode_project`.
    pub fn projects_dir(&self) -> PathBuf {
        self.dir.join("projects")
    }

    /// What Claude Code keeps for `project` on this profile: its session logs and the memory folder.
    pub fn project_dir(&self, project: &Path) -> PathBuf {
        self.projects_dir()
            .join(encode_project(project, self.world_root.as_deref()))
    }

    /// The memory notes Claude keeps for `project` on this profile.
    pub fn memory_dir(&self, project: &Path) -> PathBuf {
        self.project_dir(project).join("memory")
    }
}
