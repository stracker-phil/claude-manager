//! The open environment's lifecycle: every change of it is remembered in `recents.json`, re-arms the watcher,
//! moves the writer's read-only places along and is announced as `environment_changed`.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use super::profiles;
use super::selection::Selection;
use super::watcher::{EnvWatch, WatchPlan};
use crate::edits::writer::WritePolicy;
use crate::error::AppResult;
use crate::events::ENVIRONMENT_CHANGED_EVENT;
use crate::state::AppState;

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
}

fn announce(app: &AppHandle, change: EnvironmentChange) {
    if let Err(e) = app.emit(ENVIRONMENT_CHANGED_EVENT, change) {
        log::warn!("Couldn't announce {ENVIRONMENT_CHANGED_EVENT}: {e}");
    }
}

/// At startup: the writer's read-only places and the watcher follow the restored environment.
pub fn start(app: &AppHandle) {
    follow_profiles(app);
    watch(app);
}

/// Every known profile's plugins stay read-only, wherever a later plan writes.
fn follow_profiles(app: &AppHandle) {
    let state = app.state::<AppState>();
    let profiles = profiles::discover(&state.claude, &state.recents.get().profiles);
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
            log::warn!("Can't watch the environment's folders: {e}");
            state.environment.set_watch(None);
        }
    }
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

/// A plan wrote Claude Code's files: the next read scans again.
pub fn applied(app: &AppHandle) {
    app.state::<AppState>().environment.invalidate();
    announce(app, EnvironmentChange::Applied);
}

/// Scans again, `claude mcp list` included.
pub fn reload(app: &AppHandle) {
    app.state::<AppState>().environment.reload();
    announce(app, EnvironmentChange::Reload);
}
