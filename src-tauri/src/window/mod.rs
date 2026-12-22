//! The app's windows. Closing one hides it; the app keeps running until it quits, and the Dock icon brings the
//! main window back (ADR 0035).

pub mod settings;

use burrow_tauri::window::{MainWindow, focused_label, hide};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewWindow};

use crate::events::PAGE_COMMAND_EVENT;
use crate::state::AppState;
use crate::usage::{WindowAction, record_window};

/// Its debug prefix: `CLAUDE_MANAGER_BACKGROUND=1` keeps it from taking focus.
const MAIN_WINDOW: MainWindow = MainWindow::new("CLAUDE_MANAGER");
pub const MAIN: &str = MAIN_WINDOW.label;

/// Windows that hide instead of closing.
const REGULAR: [&str; 2] = [MAIN, settings::LABEL];

/// Unminimizes and focuses Settings; skipped with `CLAUDE_MANAGER_BACKGROUND=1` in debug builds.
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
    record_window(app, MAIN, WindowAction::Open);
    MAIN_WINDOW.show(app);
}

/// Shows the main window without bringing the app to the front; its page hears `window_opened` when it was
/// hidden.
pub fn show_main_in_background(app: &AppHandle) {
    record_window(app, MAIN, WindowAction::Open);
    MAIN_WINDOW.show_in_background(app);
}

pub fn main_visible(app: &AppHandle) -> bool {
    MAIN_WINDOW.visible(app)
}

/// Handles every run-loop event: a click on the Dock icon is recorded as opening the window, and quit leaves no
/// subprocess behind.
pub fn run_event(app: &AppHandle, event: &RunEvent) {
    if matches!(event, RunEvent::Reopen { .. }) {
        record_window(app, MAIN, WindowAction::Open);
    }
    burrow_tauri::window::run_event(app, event, &MAIN_WINDOW);
    if matches!(event, RunEvent::Exit) {
        burrow_core::process::stop_all();
    }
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
    if ours {
        record_window(app, label, WindowAction::Close);
        hide(app, label);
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

/// Hides the window in front, as its close button does.
pub fn close_focused(app: &AppHandle) {
    let Some(label) = focused_label(app) else {
        return;
    };
    if !close_requested(app, &label) {
        hide(app, &label);
    }
}

/// Asks the main window's page to run one of its own commands (`page:<id>` from the menus and the palette),
/// showing the window first.
pub fn run_page_command(app: &AppHandle, id: &str) {
    MAIN_WINDOW.run_page_command(app, id);
}
