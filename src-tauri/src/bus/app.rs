//! The bus inside the app: the app is its host, menu items spawn commands, the page runs them with
//! `run_command`.

use burrow_core::bus;
use burrow_core::log_text::sanitize_log_text;
use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};

/// The app's commands, registered once at startup and kept as Tauri state.
pub type Bus = bus::CommandBus<AppHandle, AppError>;

/// An empty bus whose failures from menus and other callers without a reply are logged.
pub fn new() -> Bus {
    Bus::new(|_, id, error: &AppError| {
        log::error!("{} failed: {:?}", sanitize_log_text(id), error.kind());
    })
}

/// Runs a command without waiting for it (menu items) and records it as used.
pub fn spawn(app: &AppHandle, id: &str) {
    crate::usage::record_command(app, id, crate::usage::Via::Menu);
    let app = app.clone();
    let id = id.to_string();
    tauri::async_runtime::spawn(async move {
        app.state::<Bus>().run(app.clone(), &id).await;
    });
}

/// The page runs commands by id; a failure comes back as the error.
#[tauri::command]
pub async fn run_command(app: AppHandle, id: String) -> AppResult<()> {
    let work = app.state::<Bus>().start(app.clone(), &id)?;
    work.await
}
