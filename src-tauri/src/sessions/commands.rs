//! Tauri commands of the Sessions page: the open project's past sessions, one to read, exporting one, and
//! resuming one in Claude Code.

use std::path::Path;
use std::sync::Arc;

use chrono::Local;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

use super::export::{Export, ExportPreview, ExportRequest, write_file};
use super::turns::turns;
use super::view::{SessionDetail, SessionList, heading, kept_days, session_detail, session_list};
use super::{LISTED_LOGS, SessionLog, is_session_id, transcript};
use crate::claude_paths::Profile;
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
        let log_paths = super::session_logs(&profile, selection.project.as_deref(), LISTED_LOGS);
        let summaries: Vec<(String, _)> = log_paths
            .iter()
            .zip(logs.summaries(&log_paths))
            .filter_map(|(path, log)| Some((super::session_id(path)?, log?)))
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
        let (log, text) = load(&handle, &profile, selection.project.as_deref(), &id)?;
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

/// The file exporting a past session would save, to preview it.
#[tauri::command]
pub async fn session_export_preview(
    app: AppHandle,
    request: ExportRequest,
) -> AppResult<ExportPreview> {
    Ok(exported(app, request).await?.preview())
}

/// Saves the export where the owner picks in the save panel; `None` when the panel is cancelled.
#[tauri::command]
pub async fn save_session_export(
    app: AppHandle,
    request: ExportRequest,
) -> AppResult<Option<String>> {
    let export = exported(app.clone(), request).await?;
    let content = export.file()?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Export Session")
        .set_file_name(export.file_name())
        .save_file(move |path| {
            let _ = tx.send(path);
        });
    let chosen = rx
        .await
        .map_err(|_| AppError::Io("The save panel closed without an answer".into()))?;
    let Some(path) = chosen else {
        return Ok(None);
    };
    let path = path
        .into_path()
        .map_err(|e| AppError::Io(format!("The chosen place is not a file path: {e}")))?;
    app.state::<AppState>().writer.check(&path)?;
    write_file(&path, &content)?;
    Ok(Some(path.display().to_string()))
}

async fn exported(app: AppHandle, request: ExportRequest) -> AppResult<Export> {
    checked(&request.id)?;
    let handle = app.clone();
    with_resolve_context(app, move |paths, _, _, selection| {
        let profile = selection.profile(paths);
        let (log, text) = load(&handle, &profile, selection.project.as_deref(), &request.id)?;
        let home = handle
            .state::<AppState>()
            .claude
            .home()
            .display()
            .to_string();
        let blocks = turns(transcript::read(text.lines()).entries);
        Ok(Export::new(&heading(&log), &blocks, &request, &home))
    })
    .await?
}

/// The log of the past session `id` (its summary and its text).
fn load(
    app: &AppHandle,
    profile: &Profile,
    project: Option<&Path>,
    id: &str,
) -> AppResult<(Arc<SessionLog>, String)> {
    let logs = &app.state::<AppState>().environment.logs;
    super::find_log(profile, project, id)
        .and_then(|path| Some((logs.summary(&path)?, super::read_log(&path)?)))
        .ok_or_else(|| not_found(id))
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
