//! `AppState`: what Tauri manages for the commands.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::claude_paths::{ClaudePaths, Profile};
use crate::connectors::McpList;
use crate::edits::Editing;
use crate::edits::writer::{FileWriter, TrashBin, WritePolicy};
use crate::environment::profiles::ProfileSources;
use crate::environment::selection::{self, Selection};
use crate::environment::session::EnvironmentState;
use crate::history::History;
use crate::launch::LaunchQueue;
use crate::preview::PreviewState;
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
    /// The session preview's switches, shared by the view, the Preview menu and the palette.
    pub preview: PreviewState,
    /// A switch from the menus or the palette waiting until the page discarded its unsaved changes.
    pub pending_switch: Mutex<Option<Selection>>,
    pub mcp: Box<dyn McpList>,
    pub terminal: Box<dyn TerminalLauncher>,
    /// `CLAUDE_CONFIG_DIR` of the environment the app was started in; never in a made-up world.
    pub launch_profile: Option<PathBuf>,
}

/// The launching environment's `CLAUDE_CONFIG_DIR` when it names an absolute folder; ignored while the app reads a
/// made-up world (the debug build's demo), which must never reach a real profile.
fn launch_profile(paths: &ClaudePaths) -> Option<PathBuf> {
    if paths.world_root().is_some() {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os("CLAUDE_CONFIG_DIR")?);
    (dir.is_absolute() && dir.is_dir()).then_some(dir)
}

/// The debug build keeps removed files in its own data folder, never in the owner's Trash (ADR 0047).
fn trash_bin(config_dir: &Path) -> TrashBin {
    if cfg!(debug_assertions) {
        TrashBin::Folder(config_dir.join("Trash"))
    } else {
        TrashBin::System
    }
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
        let launch_profile = launch_profile(&sources.claude);
        Self {
            launch_profile,
            launches: LaunchQueue::default(),
            settings: SettingsStore::open(config_dir),
            recents,
            recent_items: RecentItemsStore::open(config_dir),
            ui: UiStore::open(config_dir),
            open_environment,
            claude: sources.claude,
            writer: FileWriter::with_trash(policy, trash_bin(config_dir)),
            editing: Editing::default(),
            history,
            environment: EnvironmentState::new(selection),
            preview: PreviewState::default(),
            pending_switch: Mutex::default(),
            mcp: sources.mcp,
            terminal: sources.terminal,
        }
    }

    /// Where profiles come from: the launching environment, Settings → Profiles and the recents.
    pub fn profile_sources(&self) -> ProfileSources {
        ProfileSources {
            environment: self.launch_profile.clone(),
            added: self.settings.extra_profile_dirs(),
            recent: self.recents.get().profiles,
        }
    }

    /// Every profile, the Default one first.
    pub fn profiles(&self) -> Vec<Profile> {
        self.profile_sources().discover(&self.claude)
    }

    /// The recent projects that still exist, then the ones the open profile ran Claude Code in.
    pub fn known_projects(&self) -> Vec<PathBuf> {
        let profile = self.environment.selection().profile(&self.claude);
        selection::known_projects(
            &self.recents.get().projects,
            &selection::profile_projects(&profile),
        )
    }
}
