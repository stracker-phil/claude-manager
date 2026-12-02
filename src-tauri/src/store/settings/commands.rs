//! Tauri commands for the settings. Every change applies at once: the menu bar picks up new keys and every window
//! hears `settings_changed` (ADR 0034).

use tauri::{AppHandle, Emitter, State};

use super::{Appearance, Settings, SettingsStore};
use crate::commands::blocking;
use crate::error::AppResult;
use crate::events::SETTINGS_CHANGED_EVENT;
use crate::menu;
use crate::state::AppState;
use crate::terminal::TerminalApp;

/// Refreshes the menu bar and tells every window, when something changed.
pub fn announce(app: &AppHandle, changed: bool) {
    if !changed {
        return;
    }
    menu::refresh(app);
    if let Err(e) = app.emit(SETTINGS_CHANGED_EVENT, ()) {
        log::warn!("Couldn't announce {SETTINGS_CHANGED_EVENT}: {e}");
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.get()
}

#[tauri::command]
pub async fn set_appearance(app: AppHandle, appearance: Appearance) -> AppResult<()> {
    blocking(app, move |app, state| {
        announce(app, state.settings.set_appearance(appearance));
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_shortcut(app: AppHandle, command: String, key: Option<String>) -> AppResult<()> {
    let key = menu::shortcuts::checked(&menu::shortcuts::current_plan(&app), &command, key)?;
    save(app, move |settings| settings.set_shortcut(&command, key)).await
}

/// Gives `command` `key` and leaves `from` without one.
#[tauri::command]
pub async fn reassign_shortcut(
    app: AppHandle,
    command: String,
    key: String,
    from: String,
) -> AppResult<()> {
    let key = menu::shortcuts::checked_key(&menu::shortcuts::current_plan(&app), &command, key)?;
    save(app, move |settings| {
        settings.reassign_shortcut(&command, &key, &from)
    })
    .await
}

/// Back to the default key; `from`, when the default is its key now, is left without one in the same step.
#[tauri::command]
pub async fn reset_shortcut(
    app: AppHandle,
    command: String,
    from: Option<String>,
) -> AppResult<()> {
    save(app, move |settings| {
        settings.reset_shortcut(&command, from.as_deref())
    })
    .await
}

/// Claude Code's own share of every session, in tokens.
#[tauri::command]
pub async fn set_core_tokens(app: AppHandle, tokens: u32) -> AppResult<()> {
    save(app, move |settings| settings.set_core_tokens(tokens)).await
}

/// The every-session total above which the status bar and the overview warn.
#[tauri::command]
pub async fn set_warn_above(app: AppHandle, tokens: u32) -> AppResult<()> {
    save(app, move |settings| settings.set_warn_above(tokens)).await
}

/// The window a session gets when the session logs don't show it.
#[tauri::command]
pub async fn set_context_window(app: AppHandle, size: u32) -> AppResult<()> {
    save(app, move |settings| settings.set_context_window(size)).await
}

/// The terminal app Launch Claude Code opens.
#[tauri::command]
pub async fn set_terminal(app: AppHandle, terminal: TerminalApp) -> AppResult<()> {
    save(app, move |settings| settings.set_terminal(terminal)).await
}

/// Runs `change` on a blocking thread (it saves and syncs `settings.json`) and announces it.
async fn save(
    app: AppHandle,
    change: impl FnOnce(&SettingsStore) -> AppResult<bool> + Send + 'static,
) -> AppResult<()> {
    blocking(app, move |app, state| {
        announce(app, change(&state.settings)?);
        Ok(())
    })
    .await
}
