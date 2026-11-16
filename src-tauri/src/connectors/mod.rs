//! Connectors: the MCP servers Claude Code reports with `claude mcp list`, claude.ai connectors included.
//! `McpList` is the boundary: `ClaudeCli` runs the real command; the debug build and the tests use the stand-in
//! in `test_support::fakes` (ADR 0021, ADR 0022). Running a local program is no network code (ADR 0016).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::claude_paths::Profile;
use crate::error::{AppError, AppResult};

/// Where `claude` is installed, in order, home-relative first; an app started from the Dock has no shell `PATH`.
const CLAUDE_IN_HOME: &[&str] = &[".local/bin/claude", ".claude/local/claude"];
const CLAUDE_ABSOLUTE: &[&str] = &["/opt/homebrew/bin/claude", "/usr/local/bin/claude"];

/// The text `claude mcp list` prints for `profile`, run in `project` (or the home folder).
pub trait McpList: Send + Sync {
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String>;
}

/// The installed `claude` command.
pub struct ClaudeCli {
    home: PathBuf,
}

impl ClaudeCli {
    pub fn new(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
        }
    }

    fn program(&self) -> AppResult<PathBuf> {
        let in_home = CLAUDE_IN_HOME
            .iter()
            .map(|location| self.home.join(location));
        let absolute = CLAUDE_ABSOLUTE.iter().map(PathBuf::from);
        in_home
            .chain(absolute)
            .find(|path| path.is_file())
            .ok_or_else(|| {
                AppError::NotFound("Claude Code's `claude` command isn't installed".into())
            })
    }
}

impl McpList for ClaudeCli {
    fn list(&self, profile: &Profile, project: Option<&Path>) -> AppResult<String> {
        let mut command = Command::new(self.program()?);
        command
            .args(["mcp", "list"])
            .current_dir(project.unwrap_or(&self.home))
            .env_remove("CLAUDE_CONFIG_DIR");
        if let Some(dir) = profile.config_dir_env() {
            command.env("CLAUDE_CONFIG_DIR", dir);
        }
        let output = command.output()?;
        if !output.status.success() {
            return Err(AppError::Io(format!(
                "`claude mcp list` failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}
