//! The open environment's lifecycle (start, open, reload, applied changes) and its `environment_changed` announcements.

use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use super::selection::Selection;
use super::watcher::{EnvWatch, WatchPlan};
use crate::connectors;
use crate::edits::writer::WritePolicy;
use crate::error::AppResult;
use crate::events::ENVIRONMENT_CHANGED_EVENT;
use crate::state::AppState;
use crate::{menu, preview};

/// The payload of `environment_changed`.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentChange {
    /// Another profile or project is open.
    Selection,
    /// Claude Code's files changed outside the app.
    Files,
    /// The owner asked to scan again.
    Reload,
    /// A change the owner reviewed was applied.
    Applied,
    /// `claude mcp list` answered for the open environment: its Connectors are in.
    Connectors,
}

/// Tells the page what changed; the session preview and the menus' lists follow the environment.
fn announce(app: &AppHandle, change: EnvironmentChange) {
    if let Err(e) = app.emit(ENVIRONMENT_CHANGED_EVENT, change) {
        log::warn!("Couldn't announce {ENVIRONMENT_CHANGED_EVENT}: {e}");
    }
    preview::commands::follow_environment(app);
    menu::follow_environment(app);
}

/// At startup: the writer's read-only places, the watcher, the Preview menu and the menus' lists follow the restored
/// environment, whose Connectors are asked for.
pub fn start(app: &AppHandle) {
    follow_profiles(app);
    watch(app);
    list_connectors(app);
    preview::commands::follow_environment(app);
    menu::follow_environment(app);
}

/// Asks `claude mcp list` for the open environment on its own thread, unless its answer is kept or on its way;
/// announces `connectors` once the open environment has them.
fn list_connectors(app: &AppHandle) {
    let Some(claim) = app.state::<AppState>().environment.claim_listing() else {
        return;
    };
    spawn_named(app, "claude mcp list", move |state| {
        state
            .environment
            .list_connectors(&state.claude, state.mcp.as_ref(), claim)
            .then_some(EnvironmentChange::Connectors)
    });
}

/// Runs `work` on a thread called `name` and announces the change it returns.
fn spawn_named(
    app: &AppHandle,
    name: &str,
    work: impl FnOnce(&AppState) -> Option<EnvironmentChange> + Send + 'static,
) {
    let handle = app.clone();
    let spawned = thread::Builder::new().name(name.into()).spawn(move || {
        if let Some(change) = work(&handle.state::<AppState>()) {
            announce(&handle, change);
        }
    });
    if let Err(e) = spawned {
        log::warn!("Couldn't start the {name} thread: {e}");
    }
}

/// Every known profile's plugins stay read-only, wherever a later plan writes.
pub fn follow_profiles(app: &AppHandle) {
    let state = app.state::<AppState>();
    let profiles = state.profiles();
    state
        .writer
        .set_policy(WritePolicy::for_paths(&state.claude, &profiles));
}

/// Watches the open environment's folders, replacing the watcher of the one before.
fn watch(app: &AppHandle) {
    let state = app.state::<AppState>();
    let plan = WatchPlan::new(&state.environment.selection().target(&state.claude));
    let handle = app.clone();
    let watch = EnvWatch::start(plan, move || {
        handle.state::<AppState>().environment.invalidate();
        announce(&handle, EnvironmentChange::Files);
    });
    match watch {
        Ok(watch) => state.environment.set_watch(Some(watch)),
        Err(e) => {
            log::warn!("Can't watch the environment's folders: {:?}", e.kind());
            state.environment.set_watch(None);
        }
    }
}

/// A selection opened again shows its kept scan; its files weren't watched meanwhile, so it is scanned again on
/// its own thread and `files` announced when they changed.
fn revalidate(app: &AppHandle) {
    if !app.state::<AppState>().environment.is_scanned() {
        return;
    }
    spawn_named(app, "revalidate scan", |state| {
        state
            .environment
            .revalidate(&state.claude)
            .then_some(EnvironmentChange::Files)
    });
}

/// Opens `selection` when it differs from the open environment.
pub fn open(app: &AppHandle, selection: Selection) -> AppResult<()> {
    let state = app.state::<AppState>();
    if !state.environment.select(selection.clone()) {
        return Ok(());
    }
    if let Err(e) = remember(app, &selection) {
        log::warn!("Couldn't remember the open environment: {e}");
    }
    follow_profiles(app);
    watch(app);
    list_connectors(app);
    revalidate(app);
    announce(app, EnvironmentChange::Selection);
    Ok(())
}

/// The open environment for the next start; its project and (unless Default) profile first in the recents.
fn remember(app: &AppHandle, selection: &Selection) -> AppResult<()> {
    let state = app.state::<AppState>();
    state
        .open_environment
        .set(&selection.profile, selection.project.as_deref())?;
    if let Some(project) = &selection.project {
        state.recents.touch_project(project)?;
    }
    if !selection.profile(&state.claude).is_default() {
        state.recents.touch_profile(&selection.profile)?;
    }
    Ok(())
}

/// A plan changed where MCP servers are configured: `claude mcp list` is asked again, so a removed server doesn't
/// linger among the connectors.
pub fn servers_changed(app: &AppHandle) {
    app.state::<AppState>().environment.reload();
    list_connectors(app);
}

/// A plan wrote Claude Code's files: the next read scans again.
pub fn applied(app: &AppHandle) {
    app.state::<AppState>().environment.invalidate();
    announce(app, EnvironmentChange::Applied);
}

/// Scans again, `claude mcp list` included; looks for `claude` again where the login shell is asked.
pub fn reload(app: &AppHandle) {
    let state = app.state::<AppState>();
    connectors::reload_lookup(state.claude.home());
    state.environment.reload();
    list_connectors(app);
    announce(app, EnvironmentChange::Reload);
}
