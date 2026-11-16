//! `AppState`: what Tauri manages for the commands.

use std::path::Path;

use crate::claude_paths::ClaudePaths;
use crate::connectors::McpList;
use crate::edits::writer::{FileWriter, WritePolicy};
use crate::launch::LaunchQueue;
use crate::store::recents::RecentsStore;
use crate::store::settings::SettingsStore;
use crate::store::ui::UiStore;
use crate::terminal::TerminalLauncher;

/// The outside world the app reads and starts things in: real in release builds, faked in debug builds
/// unless the `CLAUDE_MANAGER_REAL_*` switches say otherwise (ADR 0022).
pub struct Sources {
    pub claude: ClaudePaths,
    pub mcp: Box<dyn McpList>,
    pub terminal: Box<dyn TerminalLauncher>,
}

pub struct AppState {
    pub launches: LaunchQueue,
    pub settings: SettingsStore,
    pub recents: RecentsStore,
    pub ui: UiStore,
    pub claude: ClaudePaths,
    pub writer: FileWriter,
    pub mcp: Box<dyn McpList>,
    pub terminal: Box<dyn TerminalLauncher>,
}

impl AppState {
    /// The stores saved in `config_dir`, on `sources`.
    pub fn open(config_dir: &Path, sources: Sources) -> Self {
        let policy = WritePolicy::for_paths(&sources.claude, &[sources.claude.default_profile()]);
        Self {
            launches: LaunchQueue::default(),
            settings: SettingsStore::open(config_dir),
            recents: RecentsStore::open(config_dir),
            ui: UiStore::open(config_dir),
            claude: sources.claude,
            writer: FileWriter::new(policy),
            mcp: sources.mcp,
            terminal: sources.terminal,
        }
    }
}
