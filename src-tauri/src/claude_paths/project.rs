//! A project's own Claude Code files and the managed settings folder.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPaths {
    root: PathBuf,
}

impl ProjectPaths {
    pub(super) fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn claude_md(&self) -> PathBuf {
        self.root.join("CLAUDE.md")
    }

    /// The alternative place for the project's CLAUDE.md.
    pub fn dot_claude_md(&self) -> PathBuf {
        self.dot_claude().join("CLAUDE.md")
    }

    /// Project (Only You): kept out of version control.
    pub fn local_claude_md(&self) -> PathBuf {
        self.root.join("CLAUDE.local.md")
    }

    pub fn dot_claude(&self) -> PathBuf {
        self.root.join(".claude")
    }

    pub fn settings(&self) -> PathBuf {
        self.dot_claude().join("settings.json")
    }

    /// Project (Only You) settings.
    pub fn settings_local(&self) -> PathBuf {
        self.dot_claude().join("settings.local.json")
    }

    /// Project-scoped MCP servers.
    pub fn mcp_json(&self) -> PathBuf {
        self.root.join(".mcp.json")
    }

    pub fn rules_dir(&self) -> PathBuf {
        self.dot_claude().join("rules")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.dot_claude().join("skills")
    }

    pub fn agents_dir(&self) -> PathBuf {
        self.dot_claude().join("agents")
    }

    pub fn commands_dir(&self) -> PathBuf {
        self.dot_claude().join("commands")
    }

    pub fn output_styles_dir(&self) -> PathBuf {
        self.dot_claude().join("output-styles")
    }
}

/// The managed settings an administrator deploys; read-only for the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedPaths {
    dir: PathBuf,
}

impl ManagedPaths {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.join("managed-settings.json")
    }

    pub fn claude_md(&self) -> PathBuf {
        self.dir.join("CLAUDE.md")
    }

    pub fn mcp_json(&self) -> PathBuf {
        self.dir.join("managed-mcp.json")
    }
}
