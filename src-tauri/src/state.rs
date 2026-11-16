//! `AppState`: what Tauri manages for the commands.

use crate::launch::LaunchQueue;
use crate::store::settings::SettingsStore;

#[derive(Default)]
pub struct AppState {
    pub launches: LaunchQueue,
    pub settings: SettingsStore,
}
