//! Revealing the app's own folders in Finder (Help menu, Settings → About and Privacy & Data).

use burrow_tauri::folders::{reveal, reveal_log_folder};
use tauri::AppHandle;

use crate::error::AppResult;

pub fn open_log_folder(app: &AppHandle) -> AppResult<()> {
    reveal_log_folder(app)?;
    Ok(())
}

/// The config folder with the settings and the socket.
pub fn open_data_folder() -> AppResult<()> {
    Ok(reveal(&crate::config_dir())?)
}

/// The usage log's folder, made first if nothing was recorded yet.
pub fn open_usage_folder(app: &AppHandle) -> AppResult<()> {
    Ok(reveal(&burrow_tauri::usage::folder(app)?)?)
}
