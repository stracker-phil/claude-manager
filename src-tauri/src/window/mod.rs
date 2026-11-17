//! The app's windows. Closing one hides it; the app keeps running until it quits, and the Dock icon brings the
//! main window back (ADR 0035).

pub mod navigation;
pub mod settings;

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::events::{PAGE_COMMAND_EVENT, WINDOW_OPENED_EVENT};
use crate::state::AppState;

pub const MAIN: &str = "main";

/// Windows that hide instead of closing.
const REGULAR: [&str; 2] = [MAIN, settings::LABEL];

/// Unminimizes and focuses the window; skipped with `CLAUDE_MANAGER_BACKGROUND=1` in debug builds so
/// scripts/dev never steal focus.
fn bring_to_front(window: &WebviewWindow) {
    #[cfg(debug_assertions)]
    if crate::dev::background() {
        return;
    }
    // Failing only means the window is gone; there is nothing left to bring forward.
    let _ = window.unminimize();
    let _ = window.set_focus();
}

/// Shows the hidden or minimized main window and brings it to the front.
pub fn show_main(app: &AppHandle) {
    show_main_in_background(app);
    if let Some(window) = app.get_webview_window(MAIN) {
        bring_to_front(&window);
    }
}

/// Shows the main window without bringing the app to the front; emits `WINDOW_OPENED_EVENT` when it
/// was hidden.
pub fn show_main_in_background(app: &AppHandle) {
    let opening = !main_visible(app);
    if let Some(window) = app.get_webview_window(MAIN)
        && let Err(e) = window.show()
    {
        log::warn!("Couldn't show the Claude Manager window: {e}");
    }
    if opening && let Err(e) = app.emit(WINDOW_OPENED_EVENT, ()) {
        log::warn!("Couldn't tell the page the window opened: {e}");
    }
}

pub fn main_visible(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

/// The page command that asks whether to discard unsaved changes, then closes the window.
const CONFIRM_CLOSE: &str = "editor.confirmClose";

/// Hides a regular window on close and returns true, so the close doesn't proceed. The main window with unsaved
/// changes stays and asks its page instead; once it hides, the plans waiting for review are dropped (ADR 0015).
pub fn close_requested(app: &AppHandle, label: &str) -> bool {
    if label == MAIN {
        if asks_page_about_unsaved(app) {
            return true;
        }
        app.state::<AppState>().editing.plans.clear();
    }
    let ours = REGULAR.contains(&label);
    if ours
        && let Some(window) = app.get_webview_window(label)
        && let Err(e) = window.hide()
    {
        log::warn!("Couldn't hide the {label} window: {e}");
    }
    ours
}

/// With unsaved changes, asks the main window's page to confirm the close and returns true.
fn asks_page_about_unsaved(app: &AppHandle) -> bool {
    if !app.state::<AppState>().editing.unsaved() {
        return false;
    }
    if let Err(e) = app.emit_to(MAIN, PAGE_COMMAND_EVENT, CONFIRM_CLOSE) {
        log::warn!("Couldn't ask the window about its unsaved changes: {e}");
    }
    true
}

fn focused_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.webview_windows()
        .into_values()
        .find(|window| window.is_focused().unwrap_or(false))
}

/// Hides the window in front, as its close button does.
pub fn close_focused(app: &AppHandle) {
    let Some(window) = focused_window(app) else {
        return;
    };
    if !close_requested(app, window.label())
        && let Err(e) = window.hide()
    {
        log::warn!("Couldn't hide the {} window: {e}", window.label());
    }
}

/// Asks the main window's page to run one of its own commands (`page:<id>` from the menus and the palette),
/// showing the window first.
pub fn run_page_command(app: &AppHandle, id: &str) {
    show_main(app);
    if let Err(e) = app.emit_to(MAIN, PAGE_COMMAND_EVENT, id) {
        log::warn!("Couldn't ask the window to run {id}: {e}");
    }
}
