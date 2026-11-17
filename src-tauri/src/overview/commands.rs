//! Tauri commands of the environment overview.

use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

use super::{Overview, build};
use crate::environment::commands::with_scan;
use crate::error::AppResult;

/// Milliseconds since the epoch, for dating memory notes.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

/// The open environment's overview: totals, windows, model, insights, the breakdown and the donut.
#[tauri::command]
pub async fn get_overview(app: AppHandle) -> AppResult<Overview> {
    with_scan(app, |paths, environment, scan, _| {
        build(&environment, scan, paths.home(), now_ms())
    })
    .await
}
