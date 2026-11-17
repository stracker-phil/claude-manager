//! `AppState`: what Tauri manages for the commands.

use std::path::Path;

use crate::claude_paths::ClaudePaths;
use crate::connectors::McpList;
use crate::edits::Editing;
use crate::edits::writer::{FileWriter, WritePolicy};
use crate::environment::selection::Selection;
use crate::environment::session::EnvironmentState;
use crate::history::History;
use crate::launch::LaunchQueue;
use crate::store::open_environment::OpenEnvironmentStore;
use crate::store::recent_items::RecentItemsStore;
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
    pub recent_items: RecentItemsStore,
    pub ui: UiStore,
    pub open_environment: OpenEnvironmentStore,
    pub claude: ClaudePaths,
    pub writer: FileWriter,
    pub editing: Editing,
    pub history: History,
    pub environment: EnvironmentState,
    pub mcp: Box<dyn McpList>,
    pub terminal: Box<dyn TerminalLauncher>,
}

impl AppState {
    /// The stores saved in `config_dir`, on `sources`; the history pruned.
    pub fn open(config_dir: &Path, sources: Sources) -> Self {
        let policy = WritePolicy::for_paths(&sources.claude, &[sources.claude.default_profile()]);
        let recents = RecentsStore::open(config_dir);
        let open_environment = OpenEnvironmentStore::open(config_dir);
        let selection =
            Selection::restore(&sources.claude, &open_environment.get(), &recents.get());
        let history = History::open(config_dir);
        if let Err(e) = history.prune(chrono::Utc::now()) {
            log::warn!("Pruning the history failed: {e}");
        }
        Self {
            launches: LaunchQueue::default(),
            settings: SettingsStore::open(config_dir),
            recents,
            recent_items: RecentItemsStore::open(config_dir),
            ui: UiStore::open(config_dir),
            open_environment,
            claude: sources.claude,
            writer: FileWriter::new(policy),
            editing: Editing::default(),
            history,
            environment: EnvironmentState::new(selection),
            mcp: sources.mcp,
            terminal: sources.terminal,
        }
    }
}
