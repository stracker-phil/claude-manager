//! Tauri commands of the main window's sidebar and list: the list for a query, the status bar's summary of the
//! selection, the window's remembered state, the pane widths and the review's layout (`ui.json`).

use tauri::{AppHandle, State};

use super::{ListQuery, ListView, locations, summary, view_for};
use crate::commands::blocking;
use crate::environment::commands::with_scan;
use crate::error::AppResult;
use crate::state::AppState;
use crate::store::panes::{PaneLayout, PaneWidths};
use crate::store::ui::{ReviewLayout, SidebarSelection, UiState};

/// The sidebar's groups and the list's rows for `query`; Files mode reads the locations' folders.
#[tauri::command]
pub async fn list_view(app: AppHandle, query: ListQuery) -> AppResult<ListView> {
    with_scan(app, move |paths, environment, scan, selection| {
        view_for(paths, selection, &environment, scan, &query)
    })
    .await
}

/// The status bar's line about the selection (`summary::selection_summary`).
#[tauri::command]
pub async fn selection_summary(
    app: AppHandle,
    query: ListQuery,
    sidebar: SidebarSelection,
    row: Option<String>,
) -> AppResult<String> {
    with_scan(app, move |paths, environment, scan, selection| {
        summary::selection_summary(
            &environment,
            scan,
            || locations(paths, selection, scan),
            &query,
            &sidebar,
            row.as_deref(),
        )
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
pub async fn save_ui_state(app: AppHandle, ui: UiState) -> AppResult<()> {
    blocking(app, move |_, state| {
        state.ui.update(|saved| *saved = ui).map(|_| ())
    })
    .await
}

/// The sidebar's and the list's widths as they were left, with their limits.
#[tauri::command]
pub fn pane_layout(state: State<'_, AppState>) -> PaneLayout {
    state.ui.pane_layout()
}

/// Remembers the pane widths in `ui.json`, each within its limits; the layout as saved.
#[tauri::command]
pub async fn set_pane_widths(app: AppHandle, widths: PaneWidths) -> AppResult<PaneLayout> {
    blocking(app, move |_, state| state.ui.set_pane_widths(widths)).await
}

/// How the review shows a change: inline or side by side, as it was left.
#[tauri::command]
pub fn review_layout(state: State<'_, AppState>) -> ReviewLayout {
    state.ui.review_layout()
}

/// Remembers the review's layout in `ui.json`.
#[tauri::command]
pub async fn set_review_layout(app: AppHandle, layout: ReviewLayout) -> AppResult<()> {
    blocking(app, move |_, state| {
        state.ui.set_review_layout(layout).map(|_| ())
    })
    .await
}
