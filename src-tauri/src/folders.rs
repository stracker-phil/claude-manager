//! Revealing the app's own folders in Finder (Help menu, Settings → About and Privacy & Data).

use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::error::{AppError, AppResult};

pub fn open_log_folder(app: &AppHandle) -> AppResult<()> {
    let dir = app
        .path()
        .app_log_dir()
        .map_err(|e| AppError::Io(e.to_string()))?;
    open(app, &dir)
}

/// The config folder with the settings and the socket.
pub fn open_data_folder(app: &AppHandle) -> AppResult<()> {
    open(app, &crate::config_dir())
}

fn open(app: &AppHandle, dir: &Path) -> AppResult<()> {
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| AppError::Io(e.to_string()))
}
