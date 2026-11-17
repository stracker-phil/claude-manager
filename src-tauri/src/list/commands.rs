//! Tauri commands of the main window's sidebar and list: the list for a query, the window's remembered state
//! and the review's layout (`ui.json`).

use tauri::{AppHandle, State};

use super::{ListQuery, ListView, view_for};
use crate::environment::commands::with_scan;
use crate::error::AppResult;
use crate::state::AppState;
use crate::store::ui::{ReviewLayout, UiState};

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

/// How the review shows a change: inline or side by side, as it was left.
#[tauri::command]
pub fn review_layout(state: State<'_, AppState>) -> ReviewLayout {
    state.ui.review_layout()
}

/// Remembers the review's layout in `ui.json`.
#[tauri::command]
pub fn set_review_layout(state: State<'_, AppState>, layout: ReviewLayout) -> AppResult<()> {
    state.ui.set_review_layout(layout).map(|_| ())
}
