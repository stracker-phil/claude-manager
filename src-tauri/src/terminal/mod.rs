//! Launch Claude Code in a terminal. `TerminalLauncher` is the boundary: the debug build and the tests record the
//! request (`test_support::fakes::RecordingLauncher`) unless `CLAUDE_MANAGER_REAL_LAUNCH=1` (ADR 0022).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

/// A session to start: in `project` (or the home folder), on the profile in `config_dir` (`None` for the
/// default profile).
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub project: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
}

pub trait TerminalLauncher: Send + Sync {
    fn launch(&self, request: &LaunchRequest) -> AppResult<()>;
}

/// The real terminal launcher; it refuses every launch.
pub struct SystemTerminal;

impl TerminalLauncher for SystemTerminal {
    fn launch(&self, _request: &LaunchRequest) -> AppResult<()> {
        Err(AppError::Invalid(
            "Launching Claude Code isn't available yet".into(),
        ))
    }
}
