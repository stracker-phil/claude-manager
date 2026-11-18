//! Tauri commands for the settings. Every change applies at once: the menu bar picks up new keys and every window
//! hears `settings_changed` (ADR 0034).

use tauri::{AppHandle, Emitter, State};

use super::{Appearance, Settings};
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
pub fn set_appearance(app: AppHandle, state: State<'_, AppState>, appearance: Appearance) {
    announce(&app, state.settings.set_appearance(appearance));
}

#[tauri::command]
pub fn set_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    command: String,
    key: Option<String>,
) -> AppResult<()> {
    let key = menu::shortcuts::checked(&command, key)?;
    announce(&app, state.settings.set_shortcut(&command, key)?);
    Ok(())
}

/// Gives `command` `key` and leaves `from` without one.
#[tauri::command]
pub fn reassign_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    command: String,
    key: String,
    from: String,
) -> AppResult<()> {
    let key = menu::shortcuts::checked_key(&command, key)?;
    announce(
        &app,
        state.settings.reassign_shortcut(&command, &key, &from)?,
    );
    Ok(())
}

/// Back to the default key; `from`, when the default is its key now, is left without one in the same step.
#[tauri::command]
pub fn reset_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    command: String,
    from: Option<String>,
) -> AppResult<()> {
    announce(
        &app,
        state.settings.reset_shortcut(&command, from.as_deref())?,
    );
    Ok(())
}

/// Claude Code's own share of every session, in tokens.
#[tauri::command]
pub fn set_core_tokens(app: AppHandle, state: State<'_, AppState>, tokens: u32) -> AppResult<()> {
    announce(&app, state.settings.set_core_tokens(tokens)?);
    Ok(())
}

/// The every-session total above which the status bar and the overview warn.
#[tauri::command]
pub fn set_warn_above(app: AppHandle, state: State<'_, AppState>, tokens: u32) -> AppResult<()> {
    announce(&app, state.settings.set_warn_above(tokens)?);
    Ok(())
}

/// Shows the context window `size` or hides it; the only one shown stays.
#[tauri::command]
pub fn toggle_context_window(
    app: AppHandle,
    state: State<'_, AppState>,
    size: u32,
) -> AppResult<()> {
    state.settings.toggle_context_window(size)?;
    announce(&app, true);
    Ok(())
}

/// The terminal app Launch Claude Code opens.
#[tauri::command]
pub fn set_terminal(
    app: AppHandle,
    state: State<'_, AppState>,
    terminal: TerminalApp,
) -> AppResult<()> {
    announce(&app, state.settings.set_terminal(terminal)?);
    Ok(())
}
