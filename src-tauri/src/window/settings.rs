//! The Settings window (ADR 0034): Burrow's `SettingsWindow`, built on first use and hidden on close, so it
//! reopens on the page it showed.

use std::sync::LazyLock;

use burrow_tauri::settings_window::SettingsWindow;
use tauri::AppHandle;

use crate::events::OPEN_SETTINGS_EVENT;

pub const LABEL: &str = "settings";

static WINDOW: LazyLock<SettingsWindow> = LazyLock::new(|| {
    SettingsWindow::new(
        LABEL,
        "Settings",
        "src/windows/settings/index.html",
        OPEN_SETTINGS_EVENT,
    )
});

/// Shows Settings at `page` when given (else where it was) and brings it forward.
pub fn open(app: &AppHandle, page: Option<&str>) {
    #[cfg(debug_assertions)]
    let built = tauri::Manager::get_webview_window(app, LABEL).is_none();
    let Some(window) = WINDOW.open(app, page) else {
        return;
    };
    #[cfg(debug_assertions)]
    if built {
        crate::dev::snapshot::keep_painting(&window);
    }
    super::bring_to_front(&window);
    crate::usage::record_window(app, LABEL, crate::usage::WindowAction::Open);
}
