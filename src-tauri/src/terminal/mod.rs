//! Launch Claude Code in a terminal. `TerminalLauncher` is the boundary: `SystemTerminal` opens the chosen
//! terminal app; the debug build and the tests record the request (`test_support::fakes::RecordingLauncher`)
//! unless `CLAUDE_MANAGER_REAL_LAUNCH=1` (ADR 0022).

mod apps;
pub mod commands;
pub mod script;
mod system;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use apps::{TerminalApp, TerminalInfo, application_dirs, terminals};
pub use system::SystemTerminal;

use crate::claude_paths::ClaudePaths;
use crate::environment::selection::Selection;
use crate::error::AppResult;

/// A session to start: in `project` (or the home folder), on the profile in `config_dir` (`None` for the
/// default profile), in the `terminal` app.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub project: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
    #[serde(default)]
    pub terminal: TerminalApp,
    /// A past session to resume (`claude --resume <id>`) instead of a new one.
    #[serde(default)]
    pub resume: Option<String>,
}

impl LaunchRequest {
    /// The open environment `selection` as a session to start in `terminal`.
    pub fn new(selection: Selection, paths: &ClaudePaths, terminal: TerminalApp) -> Self {
        let profile = selection.profile(paths);
        Self {
            config_dir: profile.config_dir_env().map(Path::to_path_buf),
            project: selection.project,
            terminal,
            resume: None,
        }
    }
}

pub trait TerminalLauncher: Send + Sync {
    /// Starts the session; what happened, for a toast.
    fn launch(&self, request: &LaunchRequest) -> AppResult<String>;

    /// Why no session can start now (e.g. `claude` isn't installed); `None` when one can.
    fn unavailable(&self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection(profile: &str, project: Option<&str>) -> Selection {
        Selection {
            profile: PathBuf::from(profile),
            project: project.map(PathBuf::from),
        }
    }

    #[test]
    fn the_default_profile_has_no_config_dir() {
        let paths = ClaudePaths::real(Path::new("/w/home"));

        let request = LaunchRequest::new(
            selection("/w/home/.claude", Some("/w/projects/acme-api")),
            &paths,
            TerminalApp::Ghostty,
        );

        assert_eq!(
            request,
            LaunchRequest {
                project: Some(PathBuf::from("/w/projects/acme-api")),
                config_dir: None,
                terminal: TerminalApp::Ghostty,
                resume: None,
            }
        );
    }

    #[test]
    fn another_profile_is_its_folder_and_no_project_stays_none() {
        let paths = ClaudePaths::real(Path::new("/w/home"));

        let request = LaunchRequest::new(
            selection("/w/home/.claude-work", None),
            &paths,
            TerminalApp::Warp,
        );

        assert_eq!(
            request,
            LaunchRequest {
                project: None,
                config_dir: Some(PathBuf::from("/w/home/.claude-work")),
                terminal: TerminalApp::Warp,
                resume: None,
            }
        );
    }

    #[test]
    fn a_request_without_a_resume_field_starts_a_new_session() {
        let request: LaunchRequest =
            serde_json::from_value(serde_json::json!({ "project": null, "configDir": null }))
                .unwrap();

        assert_eq!(request.resume, None);
    }

    #[test]
    fn a_request_names_the_session_to_resume_as_resume() {
        let request: LaunchRequest = serde_json::from_value(serde_json::json!({
            "project": "/w/projects/acme-api",
            "configDir": null,
            "terminal": "terminal",
            "resume": "4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f"
        }))
        .unwrap();

        assert_eq!(
            request.resume.as_deref(),
            Some("4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f")
        );
    }
}
