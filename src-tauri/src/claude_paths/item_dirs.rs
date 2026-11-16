//! The item folders of a `.claude`-shaped folder: a profile, a project's `.claude/`, the managed `.claude/` or a
//! plugin's root.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDirs {
    pub rules: PathBuf,
    pub skills: PathBuf,
    pub agents: PathBuf,
    /// Legacy commands, which Claude Code merges into skills.
    pub commands: PathBuf,
    pub output_styles: PathBuf,
}

impl ItemDirs {
    /// The folders inside `dir`.
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            rules: dir.join("rules"),
            skills: dir.join("skills"),
            agents: dir.join("agents"),
            commands: dir.join("commands"),
            output_styles: dir.join("output-styles"),
        }
    }
}

/// A plugin's own files besides its item folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPaths {
    root: PathBuf,
}

impl PluginPaths {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn item_dirs(&self) -> ItemDirs {
        ItemDirs::in_dir(&self.root)
    }

    /// `.claude-plugin/plugin.json`: name, version, and optionally hooks and MCP servers.
    pub fn manifest(&self) -> PathBuf {
        self.root.join(".claude-plugin").join("plugin.json")
    }

    pub fn hooks_json(&self) -> PathBuf {
        self.root.join("hooks").join("hooks.json")
    }

    pub fn mcp_json(&self) -> PathBuf {
        self.root.join(".mcp.json")
    }
}
