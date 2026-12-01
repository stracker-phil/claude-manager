//! History and revert: every applied plan keeps the content it replaced (`store`, in `<config dir>/history/`), a
//! file's history lists the entries that touched it (`view`), and Revert plans the inverse of an entry (`revert`),
//! reviewed and applied like any other plan (ADR 0015). `snapshot` reads what a plan replaces just before it
//! runs; `apply_recorded` applies a plan and records it.

pub mod commands;
pub mod entry;
pub mod revert;
pub mod snapshot;
pub mod store;
pub mod view;

use tauri::{AppHandle, Emitter, Manager};

use crate::edits::plan::Plan;
use crate::error::AppResult;
use crate::events::{HISTORY_CHANGED_EVENT, HISTORY_FAILED_EVENT};
use crate::state::AppState;
pub use snapshot::Snapshot;
pub use store::History;

/// Applies `plan` through the writer and records it in the history (unless it changed nothing). The plan stays
/// applied when recording fails; the page is told (`history_failed`) and the failure is logged.
pub fn apply_recorded(app: &AppHandle, plan: &Plan) -> AppResult<()> {
    let state = app.state::<AppState>();
    let changes = plan.changes();
    let snapshot = Snapshot::take(&changes);
    plan.apply(&state.writer)?;
    if plan.changes_server_config() {
        crate::environment::lifecycle::servers_changed(app);
    }
    if changes.is_empty() {
        return Ok(());
    }
    let selection = state.environment.selection();
    let recorded = state.history.record(
        snapshot,
        &plan.summary,
        &selection.profile,
        selection.project.as_deref(),
        chrono::Utc::now(),
    );
    match recorded {
        Ok(_) => announce_changed(app),
        Err(e) => {
            // By kind: the summary names items and the error their files.
            log::error!(
                "Recording a change to {} files in the history failed: {:?}",
                changes.len(),
                e.kind()
            );
            let message = format!(
                "The change was applied, but it couldn't be kept in the history, so it can't be reverted: {e}"
            );
            if let Err(e) = app.emit(HISTORY_FAILED_EVENT, message) {
                log::warn!("Couldn't announce {HISTORY_FAILED_EVENT}: {e}");
            }
        }
    }
    Ok(())
}

pub(crate) fn announce_changed(app: &AppHandle) {
    if let Err(e) = app.emit(HISTORY_CHANGED_EVENT, ()) {
        log::warn!("Couldn't announce {HISTORY_CHANGED_EVENT}: {e}");
    }
}
