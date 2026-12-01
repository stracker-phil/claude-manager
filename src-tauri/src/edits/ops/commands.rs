//! Tauri commands of the file operations: each sheet's form and live check, the plan held by id for the review,
//! applying it (which says where the result shows), and where the page goes to show it. Thin wrappers over the
//! operations.

use std::path::PathBuf;
use std::time::Instant;

use tauri::{AppHandle, Manager};

use super::places::Places;
use super::{
    LandingRow, NewFileForm, NewFileRequest, NewItemForm, NewItemHint, NewItemRequest, Operation,
    OperationCheck, OpsContext, TransferForm, TransferRequest, new_file, new_item, remove,
    transfer,
};
use crate::edits::commands::with_editor;
use crate::edits::plan::{Landing, Plan, PlanView};
use crate::environment::commands::with_scan;
use crate::environment::lifecycle;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

/// Runs `operation` on the open environment with the writer's policy and the places items may go.
async fn with_ops<R: Send + 'static>(
    app: AppHandle,
    operation: impl FnOnce(&OpsContext) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    let handle = app.clone();
    with_editor(app, move |edit| {
        let state = handle.state::<AppState>();
        let places = Places::new(
            state.profiles(),
            &state.known_projects(),
            edit.detail.selection,
        );
        operation(&OpsContext {
            detail: edit.detail,
            writer: edit.writer,
            places: &places,
        })
    })
    .await
}

/// Holds a planned operation for the review.
async fn held(
    app: AppHandle,
    plan: impl FnOnce(&OpsContext) -> AppResult<(Plan, Landing)> + Send + 'static,
) -> AppResult<PlanView> {
    held_with(app, move |context| {
        plan(context).map(|(plan, landing)| (plan, Some(landing)))
    })
    .await
}

async fn held_with(
    app: AppHandle,
    plan: impl FnOnce(&OpsContext) -> AppResult<(Plan, Option<Landing>)> + Send + 'static,
) -> AppResult<PlanView> {
    let handle = app.clone();
    let (plan, landing) = with_ops(app, plan).await?;
    let id = handle.state::<AppState>().editing.plans.hold_landing(
        plan.clone(),
        landing,
        Instant::now(),
    );
    Ok(plan.view(id))
}

/// Applies the held plan `id`, records it in the history, and returns what `result` makes of it.
async fn applied<R: Send + 'static>(
    app: AppHandle,
    id: String,
    result: impl FnOnce(&AppState, Plan, Option<Landing>) -> AppResult<R> + Send + 'static,
) -> AppResult<R> {
    let handle = app.clone();
    let applied = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let (plan, landing) = state.editing.plans.take_landing(&id, Instant::now())?;
        crate::history::apply_recorded(&handle, &plan)?;
        result(&state, plan, landing)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Applying the change failed: {e}")))?;
    // Even a failed plan may have written a file before the refusal.
    lifecycle::applied(&app);
    applied
}

/// The New Item sheet, preselected from the selected row and the sidebar group.
#[tauri::command]
pub async fn new_item_form(app: AppHandle, hint: NewItemHint) -> AppResult<NewItemForm> {
    with_ops(app, move |context| new_item::form(context, &hint)).await
}

#[tauri::command]
pub async fn check_new_item(app: AppHandle, request: NewItemRequest) -> AppResult<OperationCheck> {
    with_ops(app, move |context| new_item::check(context, &request)).await
}

#[tauri::command]
pub async fn plan_new_item(app: AppHandle, request: NewItemRequest) -> AppResult<PlanView> {
    held(app, move |context| new_item::plan(context, &request)).await
}

/// The New File sheet for the folder of the row `row`.
#[tauri::command]
pub async fn new_file_form(app: AppHandle, row: String) -> AppResult<NewFileForm> {
    with_ops(app, move |context| new_file::form(context, &row)).await
}

#[tauri::command]
pub async fn check_new_file(app: AppHandle, request: NewFileRequest) -> AppResult<OperationCheck> {
    with_ops(app, move |context| new_file::check(context, &request)).await
}

#[tauri::command]
pub async fn plan_new_file(app: AppHandle, request: NewFileRequest) -> AppResult<PlanView> {
    held(app, move |context| new_file::plan(context, &request)).await
}

/// The sheet of Duplicate, Move, Rename or Convert to Skill for the row `id`; `read_only` or `invalid` with the
/// reason when it can't be done.
#[tauri::command]
pub async fn transfer_form(
    app: AppHandle,
    operation: Operation,
    id: String,
) -> AppResult<TransferForm> {
    with_ops(app, move |context| transfer::form(context, operation, &id)).await
}

#[tauri::command]
pub async fn check_transfer(app: AppHandle, request: TransferRequest) -> AppResult<OperationCheck> {
    with_ops(app, move |context| transfer::check(context, &request)).await
}

#[tauri::command]
pub async fn plan_transfer(app: AppHandle, request: TransferRequest) -> AppResult<PlanView> {
    held(app, move |context| transfer::plan(context, &request)).await
}

/// Applies the operation's plan `id` and records it in the history; where its result shows, judged against the environment open now.
#[tauri::command]
pub async fn apply_operation(app: AppHandle, id: String) -> AppResult<Landing> {
    applied(app, id, |state, plan, landing| {
        Landing::after_apply(landing, &state.environment.selection(), &plan.summary)
    })
    .await
}

/// Where the page goes to show the file at `path` in the open environment.
#[tauri::command]
pub async fn landing_row(app: AppHandle, path: PathBuf) -> AppResult<LandingRow> {
    with_scan(app, move |_, environment, _, _| {
        super::landing_row(&environment, &path)
    })
    .await
}

/// The removal plan of the row `id`, held for the review.
#[tauri::command]
pub async fn plan_removal(app: AppHandle, id: String) -> AppResult<PlanView> {
    held_with(app, move |context| Ok((remove::plan(context, &id)?, None))).await
}

/// The plan that uninstalls the plugin `plugin_id` from the open profile, held for the review.
#[tauri::command]
pub async fn plan_plugin_removal(app: AppHandle, plugin_id: String) -> AppResult<PlanView> {
    held_with(app, move |context| {
        Ok((remove::plugin::plan(context, &plugin_id)?, None))
    })
    .await
}

/// Applies the removal plan `id` and records it in the history; returns the toast message.
#[tauri::command]
pub async fn apply_removal(app: AppHandle, id: String) -> AppResult<String> {
    applied(app, id, |_, plan, _| Ok(plan.summary)).await
}
