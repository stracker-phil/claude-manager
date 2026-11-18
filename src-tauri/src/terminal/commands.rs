//! Launch Claude Code (⇧⌘L) as a bus command, and what Settings and the toolbar ask about it.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use ts_rs::TS;

use super::{LaunchRequest, TerminalInfo, application_dirs, terminals};
use crate::bus::{Command, CommandBus};
use crate::error::{AppError, AppResult};
use crate::events::CLAUDE_LAUNCHED_EVENT;
use crate::state::AppState;

pub const LAUNCH_COMMAND: &str = "claude:launch";

/// How a launch went, for the page's toast.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    pub ok: bool,
    pub message: String,
}

/// Every terminal app for Settings → Claude Code, with whether it is installed.
#[tauri::command]
pub fn list_terminals() -> Vec<TerminalInfo> {
    let home = std::env::home_dir().unwrap_or_default();
    terminals(&application_dirs(&home))
}

/// Why Launch Claude Code is off (e.g. `claude` isn't installed); `None` while it can run.
#[tauri::command]
pub fn launch_unavailable(state: State<'_, AppState>) -> Option<String> {
    state.terminal.unavailable()
}

/// How `result` reads on the page's toast.
pub fn outcome(result: &AppResult<String>) -> LaunchOutcome {
    match result {
        Ok(message) => LaunchOutcome {
            ok: true,
            message: message.clone(),
        },
        Err(e) => LaunchOutcome {
            ok: false,
            message: e.to_string(),
        },
    }
}

/// Starts the session and tells the page how it went, so a menu item, a key, the palette, the toolbar and the
/// CLI show the same toast; returns the launch's message or why it failed.
pub async fn launch_and_announce(app: AppHandle) -> AppResult<String> {
    let worker = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = worker.state::<AppState>();
        if let Some(reason) = state.terminal.unavailable() {
            return Err(AppError::Invalid(reason));
        }
        let request = LaunchRequest::new(
            state.environment.selection(),
            &state.claude,
            state.settings.get().terminal,
        );
        state.terminal.launch(&request)
    })
    .await
    .unwrap_or_else(|e| Err(AppError::Internal(format!("The launch didn't finish: {e}"))));
    if let Err(e) = &result {
        log::error!("Launching Claude Code failed: {e}");
    }
    if let Err(e) = app.emit(CLAUDE_LAUNCHED_EVENT, outcome(&result)) {
        log::warn!("Couldn't announce {CLAUDE_LAUNCHED_EVENT}: {e}");
    }
    result
}

/// The bus command: a failure is reported on the page's toast, not returned.
async fn launch(app: AppHandle) -> AppResult<()> {
    let _ = launch_and_announce(app).await;
    Ok(())
}

pub fn register(bus: &mut CommandBus<AppHandle>) {
    bus.add(
        Command::new(LAUNCH_COMMAND, "Launch Claude Code")
            .help("Open a terminal with Claude Code in the project, on the open profile")
            .enabled_when(|app: &AppHandle| {
                app.state::<AppState>().terminal.unavailable().is_none()
            })
            .run(launch),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_successful_launch_reads_as_ok_with_its_message() {
        assert_eq!(
            outcome(&Ok("Opened Claude Code in Terminal".to_string())),
            LaunchOutcome {
                ok: true,
                message: "Opened Claude Code in Terminal".into()
            }
        );
    }

    #[test]
    fn a_failed_launch_reads_as_not_ok_with_the_error_text() {
        assert_eq!(
            outcome(&Err(AppError::NotFound("No folder at /w/gone".into()))),
            LaunchOutcome {
                ok: false,
                message: "No folder at /w/gone".into()
            }
        );
        assert_eq!(
            outcome(&Err(AppError::Io("disk full".into()))),
            LaunchOutcome {
                ok: false,
                message: "File error: disk full".into()
            }
        );
    }

    #[test]
    fn a_launch_outcome_serializes_with_ok_and_message() {
        let outcome = LaunchOutcome {
            ok: false,
            message: "Couldn't open Warp".into(),
        };

        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            serde_json::json!({ "ok": false, "message": "Couldn't open Warp" })
        );
    }
}
