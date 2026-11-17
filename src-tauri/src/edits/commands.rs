//! Tauri commands of the editor: a row's form, the live check of a draft, planning a save, applying or
//! discarding a plan by id, and the page's unsaved changes. Thin wrappers over `editor`.

use std::time::Instant;

use tauri::{AppHandle, Manager, State};

use super::draft::Draft;
use super::editor::{self, DraftCheck, EditContext, EditForm};
use super::plan::PlanView;
use crate::detail::DetailContext;
use crate::environment::commands::with_resolve_context;
use crate::environment::{cost_context, lifecycle, resolve};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Runs `view` on the open environment with the writer's policy, on a blocking thread.
pub async fn with_editor<R: Send + 'static>(
    app: AppHandle,
    view: impl FnOnce(&EditContext) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    let handle = app.clone();
    with_resolve_context(app, move |paths, scan, context, selection| {
        let environment = resolve(scan, context);
        let detail = DetailContext {
            paths,
            selection,
            environment: &environment,
            scan,
        };
        let state = handle.state::<AppState>();
        view(&EditContext {
            detail: &detail,
            cost: &cost_context(context),
            writer: &state.writer,
        })
    })
    .await?
}

/// What the editor starts from for the row `id`; `read_only` with the reason when it can't be edited.
#[tauri::command]
pub async fn item_draft(app: AppHandle, id: String) -> AppResult<EditForm> {
    with_editor(app, move |context| editor::form(context, &id)).await
}

/// The draft's errors and cost change; nothing is written.
#[tauri::command]
pub async fn check_draft(app: AppHandle, id: String, draft: Draft) -> AppResult<DraftCheck> {
    with_editor(app, move |context| editor::check(context, &id, &draft)).await
}

/// Plans saving `draft` to the row's file, made from the file the editor opened (`base`); held by id for the
/// review.
#[tauri::command]
pub async fn plan_item_edit(
    app: AppHandle,
    id: String,
    draft: Draft,
    base: String,
) -> AppResult<PlanView> {
    let handle = app.clone();
    let plan = with_editor(app, move |context| {
        editor::plan(context, &id, &draft, &base)
    })
    .await?;
    let held = handle
        .state::<AppState>()
        .editing
        .plans
        .hold(plan.clone(), Instant::now());
    Ok(plan.view(held))
}

/// Applies the plan `id` through the writer and records it in the history; the environment is read again and
/// `environment_changed` announced.
#[tauri::command]
pub async fn apply_plan(app: AppHandle, id: String) -> AppResult<()> {
    let handle = app.clone();
    let applied = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let plan = state.editing.plans.take(&id, Instant::now())?;
        crate::history::apply_recorded(&handle, &plan)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Applying the change failed: {e}")))?;
    // Even a failed plan may have written a file before the refusal.
    lifecycle::applied(&app);
    applied
}

/// Drops the plan `id` (Back to Editor).
#[tauri::command]
pub fn discard_plan(state: State<'_, AppState>, id: String) {
    state.editing.plans.discard(&id);
}

/// The page holds unsaved changes: closing the window or opening another project asks the page first.
#[tauri::command]
pub fn set_unsaved_changes(state: State<'_, AppState>, unsaved: bool) {
    state.editing.set_unsaved(unsaved);
}
