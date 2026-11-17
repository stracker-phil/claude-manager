//! Tauri commands of the detail pane: a row's detail, and Reveal in Finder for a row's file. Both take the row
//! id and act only on what the open environment knows (ADR 0018).

use std::path::PathBuf;

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::{DetailContext, ItemDetail, for_row, row_path};
use crate::edits::commands::with_editor;
use crate::edits::editor;
use crate::environment::commands::with_scan;
use crate::error::{AppError, AppResult};

/// Runs `view` on the open environment on a blocking thread.
async fn with_context<R: Send + 'static>(
    app: AppHandle,
    view: impl FnOnce(&DetailContext) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    with_scan(app, move |paths, environment, scan, selection| {
        view(&DetailContext {
            paths,
            selection,
            environment: &environment,
            scan,
        })
    })
    .await?
}

/// What the detail pane shows for the row `id`, with why it can't be edited.
#[tauri::command]
pub async fn item_detail(app: AppHandle, id: String) -> AppResult<ItemDetail> {
    with_editor(app, move |context| {
        let mut detail = for_row(context.detail, &id)?;
        detail.edit_blocked = editor::blocked(context, &id);
        Ok(detail)
    })
    .await
}

/// Shows the file or folder of the row `id` in Finder.
#[tauri::command]
pub async fn reveal_in_finder(app: AppHandle, id: String) -> AppResult<()> {
    let path: PathBuf = with_context(app.clone(), move |context| row_path(context, &id)).await?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|e| AppError::Io(format!("Couldn't show {} in Finder: {e}", path.display())))
}
