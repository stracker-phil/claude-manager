//! The usage log (catalog `usage-log`, ADR 0051) on Burrow's `usage`: one JSON line per thing the owner did, in
//! `<log dir>/usage/usage-YYYY-MM.jsonl`. Lines carry ids and kinds only: never a path, a project, an item or
//! what a file says.

pub use burrow_core::usage::{LaunchHow, UsageEvent, Via, WindowAction};
use burrow_core::usage::{UsageLog, UsageSource};
pub use burrow_tauri::usage::{close, record};
use tauri::{AppHandle, Manager, State};

use crate::bus::Bus;
use crate::error::{AppError, AppResult};

const SOURCE: UsageSource = UsageSource {
    app: "claude-manager",
    build: env!("CARGO_PKG_VERSION"),
};

/// The bus family that forwards to the page's own commands, which the page records itself.
const PAGE_FAMILY: &str = "page";

/// Starts the log, recording while `enabled` (Settings → Privacy & Data), with commands named by the bus.
pub fn manage(app: &AppHandle, enabled: bool) {
    burrow_tauri::usage::manage(app, SOURCE, enabled);
    let handle = app.clone();
    burrow_tauri::usage::name_commands_by(app, move |id| command_name(&handle.state::<Bus>(), id));
}

/// Starts or stops recording at once.
pub fn set_enabled(app: &AppHandle, on: bool) {
    if let Some(log) = app.try_state::<UsageLog>() {
        log.set_enabled(on);
    }
}

/// The name a command is recorded under: a bus command's registered id, without its family's argument
/// (`project:select:<path>` is `project:select`); None for a menu's `page:<command>`, which the page records
/// itself. An id the bus doesn't know (a page command, a palette row, `cli:<kind>`) keeps its own name, which
/// Burrow still cuts.
pub fn command_name(bus: &Bus, id: &str) -> Option<String> {
    match bus.registered_id(id) {
        Some(PAGE_FAMILY) => None,
        Some(registered) => Some(registered.to_string()),
        None => Some(id.to_string()),
    }
}

/// A bus command the owner ran from outside the page (a menu item).
pub fn record_command(app: &AppHandle, id: &str, via: Via) {
    let id = id.to_string();
    record(app, UsageEvent::Command { id, via });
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

    fn bus() -> Bus {
        let mut bus = crate::bus::new();
        crate::bus::register(&mut bus);
        bus
    }

    #[test]
    fn a_family_with_an_argument_is_named_by_its_family() {
        let bus = bus();
        for (id, expected) in [
            ("project:select:/Users/example/acme", "project:select"),
            (
                "profile:select:/Users/example/.claude-work",
                "profile:select",
            ),
        ] {
            assert_eq!(command_name(&bus, id), Some(expected.to_string()), "{id}");
        }
    }

    #[test]
    fn a_plain_bus_command_keeps_its_id() {
        let bus = bus();
        for id in ["app:settings", "project:close", "environment:reload"] {
            assert_eq!(command_name(&bus, id), Some(id.to_string()), "{id}");
        }
    }

    #[test]
    fn a_menus_page_command_is_left_for_the_page_to_record() {
        let bus = bus();
        for id in ["page:palette.open", "page:go.location./Users/example/acme"] {
            assert_eq!(command_name(&bus, id), None, "{id}");
        }
    }

    #[test]
    fn an_id_the_bus_does_not_know_passes_under_its_own_name() {
        let bus = bus();
        for id in ["view.sources", "switch", "goto", "cli:open"] {
            assert_eq!(command_name(&bus, id), Some(id.to_string()), "{id}");
        }
    }
}
