//! Tauri commands of the history: a file's entries, Show Changes, planning a revert (held by id and applied with
//! `apply_plan`, which records it in turn), what the history keeps and Clear History. Thin wrappers over `view`,
//! `revert` and `store`.

use std::path::PathBuf;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::view::{self, HistoryEntry, HistoryInfo};
use super::{announce_changed, revert};
use crate::edits::plan::PlanView;
use crate::edits::plan::diff::FileDiff;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Runs `read` with the app's state on a blocking thread.
async fn blocking<R: Send + 'static>(
    app: AppHandle,
    read: impl FnOnce(&AppState) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    tauri::async_runtime::spawn_blocking(move || read(&app.state::<AppState>()))
        .await
        .map_err(|e| AppError::Internal(format!("Reading the history failed: {e}")))?
}

/// The applied changes that touched the file at `path`, newest first.
#[tauri::command]
pub async fn file_history(app: AppHandle, path: PathBuf) -> AppResult<Vec<HistoryEntry>> {
    blocking(app, move |state| {
        Ok(view::file_history(
            &state.history,
            &path,
            state.claude.home(),
        ))
    })
    .await
}

/// What the file at `path` held before the change `id`, compared with what it holds now.
#[tauri::command]
pub async fn history_changes(app: AppHandle, id: String, path: PathBuf) -> AppResult<FileDiff> {
    blocking(app, move |state| {
        view::changes(&state.history, &id, &path, state.claude.home())
    })
    .await
}

/// Plans reverting the change `id`; held by id for the review. `conflict` when a file changed since.
#[tauri::command]
pub async fn plan_revert(app: AppHandle, id: String) -> AppResult<PlanView> {
    blocking(app, move |state| {
        let plan = revert::plan(&state.history, &id, state.claude.home())?;
        let held = state.editing.plans.hold(plan.clone(), Instant::now());
        Ok(plan.view(held))
    })
    .await
}

#[tauri::command]
pub async fn history_info(app: AppHandle) -> AppResult<HistoryInfo> {
    blocking(app, |state| Ok(view::info(&state.history))).await
}

/// Drops every entry; announces `history_changed`.
#[tauri::command]
pub async fn clear_history(app: AppHandle) -> AppResult<()> {
    let handle = app.clone();
    blocking(app, |state| state.history.clear()).await?;
    announce_changed(&handle);
    Ok(())
}
