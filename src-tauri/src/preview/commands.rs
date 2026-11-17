//! Tauri commands of the session preview.

use tauri::AppHandle;

use super::{SessionPreview, build};
use crate::environment::commands::with_resolve_context;
use crate::error::AppResult;

/// The open environment's session preview with the sources keyed in `off` switched off; nothing is written.
#[tauri::command]
pub async fn session_preview(app: AppHandle, off: Vec<String>) -> AppResult<SessionPreview> {
    with_resolve_context(app, move |paths, scan, context, _| {
        build(scan, context, &off, paths.home())
    })
    .await
}
