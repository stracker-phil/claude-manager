//! Tauri commands of navigation: Go To's items, noting an opened item, the glossary.

use tauri::{AppHandle, Manager};

use super::{GLOSSARY, GlossaryEntry, GoToItem, items_for};
use crate::commands::blocking;
use crate::environment::commands::with_scan;
use crate::error::AppResult;
use crate::state::AppState;

/// Every item of the open environment for Go To, the ones opened last first.
#[tauri::command]
pub async fn go_to_items(app: AppHandle) -> AppResult<Vec<GoToItem>> {
    let handle = app.clone();
    with_scan(app, move |_, environment, _, selection| {
        let recent = handle.state::<AppState>().recent_items.get();
        items_for(
            &environment,
            recent.items(&selection.profile, selection.project.as_deref()),
        )
    })
    .await
}

/// Remembers that the item `id` was opened in the open environment, so Go To lists it first.
#[tauri::command]
pub async fn note_item_opened(app: AppHandle, id: String) -> AppResult<()> {
    blocking(app, move |_, state| {
        let selection = state.environment.selection();
        state
            .recent_items
            .touch(&selection.profile, selection.project.as_deref(), &id)
            .map(|_| ())
    })
    .await
}

/// Every term the labels explain in their tooltips.
#[tauri::command]
pub fn glossary() -> Vec<GlossaryEntry> {
    GLOSSARY.to_vec()
}
