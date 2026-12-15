//! `claude-manager dev snapshot <path>`: a PNG of a window drawn by WebKit (Burrow's `dev::webkit`), so
//! scripts/dev capture the window while it stays in the background, covered or on another Space.

use std::path::PathBuf;

use burrow_tauri::dev::webkit;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::error::{AppError, AppResult};

/// Writes the window `label` (the main window by default) to `path` as a PNG, and returns the path.
pub async fn snapshot(app: &AppHandle, label: Option<String>, path: PathBuf) -> AppResult<String> {
    let label = label.unwrap_or_else(|| crate::window::MAIN.to_string());
    let window = app
        .get_webview_window(&label)
        .ok_or_else(|| AppError::NotFound(format!("No window `{label}` to snapshot")))?;
    webkit::snapshot(&window, &path)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    Ok(path.display().to_string())
}

/// Keeps a covered window's page painting for the scripts that drive it (`CLAUDE_MANAGER_BACKGROUND=1`).
pub fn keep_painting(window: &WebviewWindow) {
    webkit::keep_painting(window, crate::dev::PREFIX);
}
