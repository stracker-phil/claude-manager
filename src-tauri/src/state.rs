//! `AppState`: what Tauri manages for the commands.

use crate::launch::LaunchQueue;

#[derive(Default)]
pub struct AppState {
    pub launches: LaunchQueue,
}
