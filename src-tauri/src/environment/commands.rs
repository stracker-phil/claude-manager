//! Tauri and bus commands of the environment: read it, choose the profile and project (Open Project…), reload.
//! Thin wrappers over `lifecycle`.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::lifecycle;
use super::profiles::{self, ProfileEntry, ProfileInfo};
use super::selection::{self, ProjectInfo, Selection};
use super::switching;
use super::{Environment, ResolveContext, resolve};
use crate::bus::{Command, CommandBus};
use crate::claude_paths::{ClaudePaths, DEMO_PROJECTS_DIR};
use crate::commands::blocking;
use crate::error::{AppError, AppResult};
use crate::menu;
use crate::scan::Scan;
use crate::state::AppState;
use crate::store::settings::commands as settings_commands;
use crate::window;

pub(super) fn existing_folder(path: &Path) -> AppResult<PathBuf> {
    if path.is_absolute() && path.is_dir() {
        Ok(path.to_path_buf())
    } else {
        Err(AppError::NotFound(format!(
            "No folder at {}",
            path.display()
        )))
    }
}

/// Runs `view` on a blocking thread with the open environment, the scan it was resolved from and the selection.
pub async fn with_scan<R: Send + 'static>(
    app: AppHandle,
    view: impl FnOnce(&ClaudePaths, Environment, &Scan, &Selection) -> R + Send + 'static,
) -> AppResult<R> {
    with_resolve_context(app, move |paths, scan, context, selection| {
        view(paths, resolve(scan, context), scan, selection)
    })
    .await
}

/// Runs `view` on a blocking thread with the open environment's scan, what resolving it needs and the selection.
pub async fn with_resolve_context<R: Send + 'static>(
    app: AppHandle,
    view: impl FnOnce(&ClaudePaths, &Scan, &ResolveContext, &Selection) -> R + Send + 'static,
) -> AppResult<R> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let budget = state.settings.get().budget();
        state
            .environment
            .with_context(&state.claude, budget, |scan, context, selection| {
                view(&state.claude, scan, context, selection)
            })
    })
    .await
    .map_err(|e| AppError::Internal(format!("Reading the environment failed: {e}")))
}

/// The open environment with every item, its cost and the totals; the first read after a change scans the files.
#[tauri::command]
pub async fn get_environment(app: AppHandle) -> AppResult<Environment> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let budget = state.settings.get().budget();
        state.environment.environment(&state.claude, budget)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Scanning the environment failed: {e}")))
}

/// Opens the project folder at `path` in the open profile; `None` closes the project.
#[tauri::command]
pub async fn select_project(app: AppHandle, path: Option<PathBuf>) -> AppResult<()> {
    blocking(app, move |app, state| {
        let project = path.as_deref().map(existing_folder).transpose()?;
        let profile = state.environment.selection().profile;
        lifecycle::open(app, Selection { profile, project })
    })
    .await
}

/// Opens the profile in the folder at `path`, keeping the open project.
#[tauri::command]
pub async fn select_profile(app: AppHandle, path: PathBuf) -> AppResult<()> {
    blocking(app, move |app, state| {
        let profile = existing_folder(&path)?;
        let project = state.environment.selection().project;
        lifecycle::open(app, Selection { profile, project })
    })
    .await
}

/// Opens the profile in the folder `profile` with the project folder `project` (`None`: no project) at once,
/// to show what an operation put elsewhere.
#[tauri::command]
pub async fn select_environment(
    app: AppHandle,
    profile: PathBuf,
    project: Option<PathBuf>,
) -> AppResult<()> {
    blocking(app, move |app, _| {
        let profile = existing_folder(&profile)?;
        let project = project.as_deref().map(existing_folder).transpose()?;
        lifecycle::open(app, Selection { profile, project })
    })
    .await
}

/// Every profile, the Default one first.
#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> Vec<ProfileInfo> {
    state
        .profiles()
        .iter()
        .map(|profile| ProfileInfo::new(&state.claude, profile))
        .collect()
}

/// Every profile as Settings → Profiles lists it, the Default one first.
#[tauri::command]
pub fn profile_entries(state: State<'_, AppState>) -> Vec<ProfileEntry> {
    state.profile_sources().entries(&state.claude)
}

/// The folder panel for Settings → Profiles → Add Folder…; the chosen folder is listed as a profile from then on.
/// Debug builds start in the demo world's home.
#[tauri::command]
pub async fn choose_profile_dir(app: AppHandle) -> AppResult<()> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Add Profile Folder");
    dialog = dialog.set_directory(app.state::<AppState>().claude.home());
    dialog.pick_folder(move |path| {
        let _ = tx.send(path);
    });
    let chosen = rx
        .await
        .map_err(|_| AppError::Io("The folder panel closed without an answer".into()))?;
    let Some(path) = chosen else {
        return Ok(());
    };
    let path = path
        .into_path()
        .map_err(|e| AppError::Io(format!("The chosen folder is not a file path: {e}")))?;
    add_profile_dir(&app, &path)
}

fn add_profile_dir(app: &AppHandle, dir: &Path) -> AppResult<()> {
    let state = app.state::<AppState>();
    let dir = profiles::checked_new_profile(&state.claude, &state.profiles(), dir)?;
    let changed = state.settings.add_profile_dir(&dir)?;
    profiles_changed(app, changed);
    Ok(())
}

/// Takes the added or recently opened profile at `path` off the list; an open profile stays open.
#[tauri::command]
pub async fn remove_profile_dir(app: AppHandle, path: PathBuf) -> AppResult<()> {
    blocking(app, move |app, state| {
        let removed = state.settings.remove_profile_dir(&path)?;
        let forgotten = state.recents.forget_profile(&path)?;
        state.recent_items.forget_profile(&path)?;
        profiles_changed(app, removed || forgotten);
        Ok(())
    })
    .await
}

/// The writer's read-only places follow the profiles, and every window hears `settings_changed`.
fn profiles_changed(app: &AppHandle, changed: bool) {
    if changed {
        lifecycle::follow_profiles(app);
        menu::follow_environment(app);
    }
    settings_commands::announce(app, changed);
}

/// The recent projects that still exist, most recent first, then the ones the open profile ran Claude Code in.
#[tauri::command]
pub fn recent_projects(state: State<'_, AppState>) -> Vec<ProjectInfo> {
    let profile = state.environment.selection().profile(&state.claude);
    selection::recent_projects(&state.claude, &state.recents.get(), &profile)
}

/// Scans again, `claude mcp list` included.
#[tauri::command]
pub fn reload_environment(app: AppHandle) {
    lifecycle::reload(&app);
}

/// The page command that asks whether to discard unsaved changes, then runs Open Project… again.
const CONFIRM_OPEN_PROJECT: &str = "editor.confirmOpenProject";

/// The folder panel; the chosen folder opens as the project. Debug builds start in the demo world's `~/Projects`.
/// With unsaved changes in the window, the page asks first.
async fn choose_project(app: AppHandle) -> AppResult<()> {
    if app.state::<AppState>().editing.unsaved() {
        window::run_page_command(&app, CONFIRM_OPEN_PROJECT);
        return Ok(());
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Open Project");
    let state = app.state::<AppState>();
    if state.claude.world_root().is_some() {
        dialog = dialog.set_directory(state.claude.home().join(DEMO_PROJECTS_DIR));
    }
    dialog.pick_folder(move |path| {
        let _ = tx.send(path);
    });
    let chosen = rx
        .await
        .map_err(|_| AppError::Io("The folder panel closed without an answer".into()))?;
    let Some(path) = chosen else {
        return Ok(());
    };
    let path = path
        .into_path()
        .map_err(|e| AppError::Io(format!("The chosen folder is not a file path: {e}")))?;
    select_project(app, Some(path)).await
}

pub fn register(bus: &mut CommandBus<AppHandle>) {
    bus.add(
        Command::new("project:open", "Open Project…")
            .help("Choose a project folder to open")
            .run(choose_project),
    );
    bus.add(
        Command::new("environment:reload", "Reload")
            .help("Scan Claude Code's files again")
            .run(|app| async move {
                lifecycle::reload(&app);
                Ok(())
            }),
    );
    switching::register(bus);
}
