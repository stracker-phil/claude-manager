//! Prints the running app's replies for people; `--json` prints them as they came.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::report::{EnvironmentReport, ItemReport, LaunchReport, ListReport, SessionReport};
use super::text;
use crate::ipc::IpcMessage;
use crate::menu::catalog::CommandEntry;

/// The reply to `claude-manager status`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatusReport {
    pub version: String,
    pub window_visible: bool,
}

/// The text for `result`, the reply to `message`; `None` when the subcommand prints nothing (`open`, `show`).
pub fn render(message: &IpcMessage, result: &Value) -> Result<Option<String>, String> {
    Ok(match message {
        IpcMessage::Status => Some(status_text(&read::<StatusReport>(result)?)),
        IpcMessage::List { .. } => Some(text::list(&read::<ListReport>(result)?)),
        IpcMessage::Item { .. } | IpcMessage::File { .. } => {
            Some(text::item(&read::<ItemReport>(result)?))
        }
        IpcMessage::Session => Some(text::session(&read::<SessionReport>(result)?)),
        IpcMessage::Environment => Some(text::environment(&read::<EnvironmentReport>(result)?)),
        IpcMessage::Launch => Some(read::<LaunchReport>(result)?.message),
        IpcMessage::Commands => Some(commands_text(&read::<Vec<CommandEntry>>(result)?)),
        #[cfg(debug_assertions)]
        IpcMessage::DevSeed { .. } | IpcMessage::DevSnapshot { .. } => {
            Some(read::<String>(result)?)
        }
        _ => None,
    })
}

fn read<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    T::deserialize(value)
        .map_err(|e| format!("The running Claude Manager sent an unexpected reply: {e}"))
}

fn status_text(report: &StatusReport) -> String {
    let window = if report.window_visible {
        "visible"
    } else {
        "hidden"
    };
    format!("Claude Manager {}\nwindow: {window}", report.version)
}

/// One line per command: its id, its key, its title, and "(unavailable)" while it can't run; tab-separated.
pub fn commands_text(commands: &[CommandEntry]) -> String {
    commands
        .iter()
        .map(|command| {
            let state = if command.enabled == Some(false) {
                " (unavailable)"
            } else {
                ""
            };
            format!(
                "{}\t{}\t{}{state}",
                command.id,
                command.key.as_deref().unwrap_or_default(),
                command.title
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
