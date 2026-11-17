//! Debug-build conveniences for driving the app from scripts/dev without disturbing the owner: window
//! placement, background launches, running JavaScript, the demo-source switches and `dev seed` (ADR 0023). Only compiled into debug builds
//! (`#[cfg(debug_assertions)]` on the module and its call sites).

pub mod snapshot;

/// `CLAUDE_MANAGER_WINDOW_FRAME="x,y,width,height"` (logical points) places the main window.
pub fn window_frame() -> Option<(f64, f64, f64, f64)> {
    parse_frame(&std::env::var("CLAUDE_MANAGER_WINDOW_FRAME").ok()?)
}

/// `CLAUDE_MANAGER_BACKGROUND=1` keeps the windows from taking focus.
pub fn background() -> bool {
    std::env::var("CLAUDE_MANAGER_BACKGROUND").is_ok_and(|v| v == "1")
}

/// `CLAUDE_MANAGER_REAL_CLAUDE=1` reads the real Claude Code files, read-only, instead of the demo world.
pub fn real_claude() -> bool {
    std::env::var("CLAUDE_MANAGER_REAL_CLAUDE").is_ok_and(|v| v == "1")
}

/// `CLAUDE_MANAGER_STAND_IN_MCP_DELAY_MS=<ms>` makes the stand-in `claude mcp list` answer only after that pause,
/// as the real command does while it health-checks every server.
pub fn stand_in_mcp_delay() -> Option<std::time::Duration> {
    let ms = std::env::var("CLAUDE_MANAGER_STAND_IN_MCP_DELAY_MS").ok()?;
    ms.trim().parse().ok().map(std::time::Duration::from_millis)
}

/// `CLAUDE_MANAGER_REAL_LAUNCH=1` opens a real terminal instead of recording the launch.
pub fn real_launch() -> bool {
    std::env::var("CLAUDE_MANAGER_REAL_LAUNCH").is_ok_and(|v| v == "1")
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
    use tauri::Manager;
    let (label, js) = match js.strip_prefix('@').and_then(|rest| rest.split_once('\n')) {
        Some((label, rest)) => (label.trim(), rest),
        None => (crate::window::MAIN, js),
    };
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    if let Err(e) = window.eval(js) {
        log::warn!("Couldn't evaluate script from scripts/dev: {e}");
    }
}

pub(crate) fn parse_frame(raw: &str) -> Option<(f64, f64, f64, f64)> {
    let v: Vec<f64> = raw
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    if !v.iter().all(|n| n.is_finite()) {
        return None;
    }
    match v[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => Some((x, y, w, h)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_with_four_numbers_parses() {
        for (raw, expected) in [
            ("10,20,800,600", (10.0, 20.0, 800.0, 600.0)),
            (" 10 , 20 , 800 , 600 ", (10.0, 20.0, 800.0, 600.0)),
            ("-1440,-30,1440.5,900", (-1440.0, -30.0, 1440.5, 900.0)),
        ] {
            assert_eq!(parse_frame(raw), Some(expected), "{raw}");
        }
    }

    #[test]
    fn a_frame_without_exactly_four_numbers_is_refused() {
        for raw in ["", "1,2,3", "1,2,3,4,5", "1,2,3,"] {
            assert_eq!(parse_frame(raw), None, "{raw}");
        }
    }

    #[test]
    fn a_frame_with_no_positive_size_is_refused() {
        for raw in ["0,0,0,600", "0,0,800,0", "0,0,-800,600", "0,0,800,-600"] {
            assert_eq!(parse_frame(raw), None, "{raw}");
        }
    }

    #[test]
    fn a_frame_with_non_finite_or_garbage_values_is_refused() {
        for raw in [
            "NaN,0,800,600",
            "0,0,inf,600",
            "0,0,800,infinity",
            "0,-inf,800,600",
            "a,b,c,d",
            "1;2;3;4",
        ] {
            assert_eq!(parse_frame(raw), None, "{raw}");
        }
    }
}
