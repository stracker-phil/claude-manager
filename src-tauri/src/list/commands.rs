//! Tauri commands of the main window's sidebar and list: the list for a query, and the window's remembered state
//! (`ui.json`).

use tauri::{AppHandle, State};

use super::{ListQuery, ListView, view_for};
use crate::environment::commands::with_scan;
use crate::error::AppResult;
use crate::state::AppState;
use crate::store::ui::UiState;

/// The sidebar's groups and the list's rows for `query`; Files mode reads the locations' folders.
#[tauri::command]
pub async fn list_view(app: AppHandle, query: ListQuery) -> AppResult<ListView> {
    with_scan(app, move |paths, environment, scan, selection| {
        view_for(paths, selection, &environment, scan, &query)
    })
    .await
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
