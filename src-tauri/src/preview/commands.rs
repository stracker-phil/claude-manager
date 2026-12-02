//! Tauri and bus commands of the session preview: read it, switch a source (`preview:include:<key>`), reset it.
//! Every change goes through the bus, so the view, the Preview menu and the palette share one state.

use burrow_core::bus::Spec;
use tauri::{AppHandle, Emitter, Manager};

use super::{PreviewState, PreviewSwitches, SessionPreview, build};
use crate::bus::Bus;
use crate::environment::commands::with_resolve_context;
use crate::environment::{Environment, resolve};
use crate::error::AppResult;
use crate::events::PREVIEW_CHANGED_EVENT;
use crate::menu;
use crate::state::AppState;

pub const INCLUDE_PREFIX: &str = "preview:include:";
pub const RESET_COMMAND: &str = "preview:reset";

/// The open environment's session preview with the switches applied; nothing is written.
#[tauri::command]
pub async fn session_preview(app: AppHandle) -> AppResult<SessionPreview> {
    let switches = app.state::<AppState>().preview.switches();
    with_resolve_context(app, move |paths, scan, context, _| {
        build(scan, context, &switches, paths.home())
    })
    .await
}

/// What the preview leaves out and turns on.
#[tauri::command]
pub fn preview_switches(app: AppHandle) -> PreviewSwitches {
    app.state::<AppState>().preview.switches()
}

/// Resolves the open environment and runs `change` on the preview's state with it; announces a change and shows
/// the sources in the Preview menu. Nothing changes when another environment opened while this one was scanned:
/// its own `follow_environment` follows.
async fn switch(
    app: &AppHandle,
    change: impl FnOnce(&PreviewState, &Environment) -> AppResult<bool> + Send + 'static,
) -> AppResult<()> {
    let handle = app.clone();
    let changed = with_resolve_context(app.clone(), move |_, scan, context, selection| {
        let state = handle.state::<AppState>();
        if *selection != state.environment.selection() {
            return Ok(false);
        }
        change(&state.preview, &resolve(scan, context))
    })
    .await??;
    // The sources can change with the environment even when the switches don't.
    if changed {
        announce(app);
    } else {
        menu::refresh(app);
    }
    Ok(())
}

fn announce(app: &AppHandle) {
    if let Err(e) = app.emit(PREVIEW_CHANGED_EVENT, ()) {
        log::warn!("Couldn't announce {PREVIEW_CHANGED_EVENT}: {e}");
    }
    menu::refresh(app);
}

/// After the environment changed: the switches keep only what its layers show, and the Preview menu lists its
/// sources. Runs as a spawned task, since the next read may scan.
pub fn follow_environment(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = switch(&app, |preview, environment| Ok(preview.follow(environment))).await {
            log::warn!("Couldn't list the session preview's sources: {e}");
        }
    });
}

pub fn register(bus: &mut Bus) {
    bus.add_family(
        Spec::new(INCLUDE_PREFIX, "Include Source")
            .help("Put a source into the session preview or leave it out; a plugin that is turned off is turned on")
            .hidden()
            .family("<source>")
            .run(|app, key| async move {
                switch(&app, move |preview, environment| {
                    preview.include(&key, environment)
                })
                .await
            }),
    );
    bus.add(
        Spec::new(RESET_COMMAND, "Reset Preview")
            .help("Put every source back into the session preview as the environment has it")
            .enabled_when(|app: &AppHandle| !app.state::<AppState>().preview.switches().is_empty())
            .run(|app| async move {
                switch(&app, |preview, environment| Ok(preview.reset(environment))).await
            }),
    );
}
