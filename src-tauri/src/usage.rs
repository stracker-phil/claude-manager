//! The usage log (catalog `usage-log`, ADR 0051) on Burrow's `usage`: one JSON line per thing the owner did, in
//! `<log dir>/usage/usage-YYYY-MM.jsonl`. Lines carry ids and kinds only: never a path, a project, an item or
//! what a file says.

use burrow_core::usage::{UsageLog, UsageSource, usage_id};
pub use burrow_core::usage::{LaunchHow, UsageEvent, Via, WindowAction};
pub use burrow_tauri::usage::{close, record};
use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};

const SOURCE: UsageSource = UsageSource {
    app: "claude-manager",
    build: env!("CARGO_PKG_VERSION"),
};

/// The bus family that forwards to the page's own commands, which the page records itself.
const PAGE_PREFIX: &str = "page:";

/// Starts the log, recording while `enabled` (Settings → Privacy & Data).
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
}

/// Starts or stops recording at once.
pub fn set_enabled(app: &AppHandle, on: bool) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.set_enabled(on);
    }
}

/// The command id a bus command is recorded under, without its family's argument (`project:select:<path>` is
/// `project:select`); None for the page's commands, which the page records.
pub fn command_id(id: &str) -> Option<String> {
    (!id.starts_with(PAGE_PREFIX)).then(|| usage_id(id))
}

/// A bus command the owner ran from outside the page (a menu item).
pub fn record_command(app: &AppHandle, id: &str, via: Via) {
    if let Some(id) = command_id(id) {
        record(app, UsageEvent::Command { id, via });
    }
}

/// A request from the CLI, by its kind only (`cli:open`).
pub fn record_cli(app: &AppHandle, kind: &str) {
    let id = format!("cli:{}", kind.to_lowercase());
    record(app, UsageEvent::Command { id, via: Via::Cli });
}

/// A window opening, coming to the front or closing.
pub fn record_window(app: &AppHandle, label: &str, action: WindowAction) {
    let name = label.to_string();
    record(app, UsageEvent::Window { name, action });
}

/// What the page saw the owner do: commands by key, palette or button, views, overlays and error kinds.
#[tauri::command]
pub fn usage_record(app: AppHandle, event: UsageEvent) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.record_from_page(event);
    }
}

/// Shows the usage folder in Finder, made first if nothing was recorded yet.
pub fn show_folder(app: &AppHandle) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let io = |e: &dyn std::fmt::Display| AppError::Io(e.to_string());
    let log: State<'_, UsageLog> = app
        .try_state()
        .ok_or_else(|| io(&"The usage log has no folder"))?;
    let dir = log.dir();
    burrow_core::fs::create_private_dir(dir).map_err(|e| io(&e))?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| io(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_argument_is_cut_from_the_recorded_command() {
        for (id, expected) in [
            ("project:select:/Users/example/acme", "project:select"),
            ("profile:select:/Users/example/.claude-work", "profile:select"),
        ] {
            assert_eq!(command_id(id).as_deref(), Some(expected), "{id}");
        }
    }

    #[test]
    fn a_plain_command_is_recorded_as_it_is() {
        for id in ["app:settings", "project:close", "environment:reload"] {
            assert_eq!(command_id(id).as_deref(), Some(id), "{id}");
        }
    }

    #[test]
    fn page_commands_are_left_to_the_page_to_record() {
        for id in ["page:go.location./Users/example/acme", "page:palette.open"] {
            assert_eq!(command_id(id), None, "{id}");
        }
    }
}

