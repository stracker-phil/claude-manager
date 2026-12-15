//! Debug-build conveniences for driving the app from scripts/dev without disturbing the owner: window
//! placement, background launches, running JavaScript, the demo-source switches and `dev seed` (ADR 0023). Only compiled into debug builds
//! (`#[cfg(debug_assertions)]` on the module and its call sites).

pub mod snapshot;

pub const PREFIX: &str = "CLAUDE_MANAGER";

/// `CLAUDE_MANAGER_WINDOW_FRAME="x,y,width,height"` (logical points) places the main window.
pub fn apply_window_frame(window: &tauri::WebviewWindow) {
    if let Some(frame) = burrow_tauri::dev::window_frame(PREFIX) {
        burrow_tauri::dev::place(window, frame);
    }
}

/// `CLAUDE_MANAGER_BACKGROUND=1` keeps the windows from taking focus.
pub fn background() -> bool {
    burrow_tauri::dev::background(PREFIX)
}

/// `CLAUDE_MANAGER_REAL_CLAUDE=1` reads the real Claude Code files, read-only, instead of the demo world.
pub fn real_claude() -> bool {
    burrow_tauri::dev::flag(PREFIX, "REAL_CLAUDE")
}

/// `CLAUDE_MANAGER_STAND_IN_MCP_DELAY_MS=<ms>` makes the stand-in `claude mcp list` answer only after that pause,
/// as the real command does while it health-checks every server.
pub fn stand_in_mcp_delay() -> Option<std::time::Duration> {
    let ms = burrow_tauri::dev::var(PREFIX, "STAND_IN_MCP_DELAY_MS")?;
    ms.trim().parse().ok().map(std::time::Duration::from_millis)
}

/// `CLAUDE_MANAGER_REAL_LAUNCH=1` opens a real terminal instead of recording the launch.
pub fn real_launch() -> bool {
    burrow_tauri::dev::flag(PREFIX, "REAL_LAUNCH")
}

/// `claude-manager dev seed --yes`: a fresh demo world, its recents and its added profile folder, and no history. Refused without `yes`, and while the
/// app reads the real Claude Code files.
pub fn seed(app: &tauri::AppHandle, yes: bool) -> crate::error::AppResult<String> {
    use crate::error::AppError;
    use tauri::Manager;
    if !yes {
        return Err(AppError::Invalid(
            "Seeding replaces the demo world; pass --yes to seed".into(),
        ));
    }
    let state = app.state::<crate::state::AppState>();
    if state.claude.read_only() {
        return Err(AppError::ReadOnly(
            "The app reads the real Claude Code files (CLAUDE_MANAGER_REAL_CLAUDE=1); restart it without".into(),
        ));
    }
    let world = crate::test_support::demo::seed(&crate::config_dir())?;
    state.recents.replace(world.recents())?;
    if state
        .settings
        .add_profile_dir(world.sandbox_profile().dir())?
    {
        crate::store::settings::commands::announce(app, true);
    }
    state.history.clear()?;
    crate::history::announce_changed(app);
    Ok(format!(
        "Seeded the demo world in {}",
        world.root().display()
    ))
}

/// Runs JavaScript sent by `scripts/dev/js.sh` in the main window, or in another one named by a first
/// line `@<label>`.
pub fn eval(app: &tauri::AppHandle, js: &str) {
    burrow_tauri::dev::eval(app, crate::window::MAIN, js);
}
