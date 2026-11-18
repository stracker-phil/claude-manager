//! Tauri commands of the Sessions page: the open project's past sessions, one to read, and resuming one in
//! Claude Code.

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};

use super::view::{SessionDetail, SessionList, kept_days, session_detail, session_list};
use super::{LISTED_LOGS, SessionLog, is_session_id, transcript};
use crate::environment::commands::with_resolve_context;
use crate::environment::setting_number;
use crate::error::{AppError, AppResult};
use crate::events::CLAUDE_LAUNCHED_EVENT;
use crate::state::AppState;
use crate::terminal::LaunchRequest;
use crate::terminal::commands::outcome;

/// The open project's past sessions, newest first.
#[tauri::command]
pub async fn session_list_view(app: AppHandle) -> AppResult<SessionList> {
    let handle = app.clone();
    with_resolve_context(app, move |paths, scan, _, selection| {
        let logs = &handle.state::<AppState>().environment.logs;
        let profile = selection.profile(paths);
        let summaries: Vec<(String, _)> =
            super::session_logs(&profile, selection.project.as_deref(), LISTED_LOGS)
                .into_iter()
                .filter_map(|path| Some((super::session_id(&path)?, logs.summary(&path)?)))
                .collect();
        let borrowed: Vec<(String, &SessionLog)> = summaries
            .iter()
            .map(|(id, log)| (id.clone(), log.as_ref()))
            .collect();
        session_list(&borrowed, cleanup_days(scan), Local::now())
    })
    .await
}

/// The past session `id` of the open project, to read.
#[tauri::command]
pub async fn session_detail_view(app: AppHandle, id: String) -> AppResult<SessionDetail> {
    checked(&id)?;
    let handle = app.clone();
    with_resolve_context(app, move |paths, scan, context, selection| {
        let logs = &handle.state::<AppState>().environment.logs;
        let profile = selection.profile(paths);
        let (log, text) = super::find_log(&profile, selection.project.as_deref(), &id)
            .and_then(|path| Some((logs.summary(&path)?, super::read_log(&path)?)))
            .ok_or_else(|| not_found(&id))?;
        let large_window = log
            .model
            .as_deref()
            .is_some_and(|model| logs.has_large_window(&profile, model));
        Ok(session_detail(
            &id,
            &log,
            transcript::read(text.lines()),
            large_window,
            cleanup_days(scan),
            &context.budget,
            Local::now(),
        ))
    })
    .await?
}

/// Starts Claude Code on the past session `id` in the open project, as a launch does.
#[tauri::command]
pub async fn resume_session(app: AppHandle, id: String) -> AppResult<String> {
    checked(&id)?;
    let worker = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = worker.state::<AppState>();
        if let Some(reason) = state.terminal.unavailable() {
            return Err(AppError::Invalid(reason));
        }
        let request = LaunchRequest {
            resume: Some(id),
            ..LaunchRequest::new(
                state.environment.selection(),
                &state.claude,
                state.settings.get().terminal,
            )
        };
        state.terminal.launch(&request)
    })
    .await
    .unwrap_or_else(|e| Err(AppError::Internal(format!("The launch didn't finish: {e}"))));
    if let Err(e) = app.emit(CLAUDE_LAUNCHED_EVENT, outcome(&result)) {
        log::warn!("Couldn't announce {CLAUDE_LAUNCHED_EVENT}: {e}");
    }
    result
}

fn cleanup_days(scan: &crate::scan::Scan) -> i64 {
    kept_days(setting_number(scan, "cleanupPeriodDays"))
}

/// Only an id that can name a log reaches the files or `claude --resume`.
fn checked(id: &str) -> AppResult<()> {
    if is_session_id(id) {
        Ok(())
    } else {
        Err(not_found(id))
    }
}

fn not_found(id: &str) -> AppError {
    AppError::NotFound(format!("No session {id}"))
}
