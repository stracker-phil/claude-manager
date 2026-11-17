//! Tauri commands of the main window's sidebar and list: the list for a query, and the window's remembered state
//! (`ui.json`).

use tauri::{AppHandle, Manager, State};

use super::{ListQuery, ListView, view_for};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::store::ui::UiState;

/// The sidebar's groups and the list's rows for `query`; Files mode reads the locations' folders.
#[tauri::command]
pub async fn list_view(app: AppHandle, query: ListQuery) -> AppResult<ListView> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let core_tokens = state.settings.get().core_tokens;
        state.environment.with_scan(
            &state.claude,
            state.mcp.as_ref(),
            core_tokens,
            |environment, scan, selection| {
                view_for(&state.claude, selection, &environment, scan, &query)
            },
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Listing the environment failed: {e}")))
}

/// How the main window was left.
#[tauri::command]
pub fn get_ui_state(state: State<'_, AppState>) -> UiState {
    state.ui.get()
}

/// Remembers how the main window is now.
#[tauri::command]
pub fn save_ui_state(state: State<'_, AppState>, ui: UiState) -> AppResult<()> {
    state.ui.update(|saved| *saved = ui).map(|_| ())
}
