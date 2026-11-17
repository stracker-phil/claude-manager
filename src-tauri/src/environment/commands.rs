//! Tauri and bus commands of the environment: read it, choose the profile and project (Open Project…), reload.
//! Thin wrappers over `lifecycle`.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::lifecycle;
use super::profiles::{self, ProfileInfo};
use super::selection::{self, ProjectInfo, Selection};
use super::{Environment, ResolveContext, resolve};
use crate::bus::{Command, CommandBus};
use crate::claude_paths::ClaudePaths;
use crate::error::{AppError, AppResult};
use crate::scan::Scan;
use crate::state::AppState;
use crate::window;

fn existing_folder(path: &Path) -> AppResult<PathBuf> {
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
        let core_tokens = state.settings.get().core_tokens;
        state.environment.with_context(
            &state.claude,
            state.mcp.as_ref(),
            core_tokens,
            |scan, context, selection| view(&state.claude, scan, context, selection),
        )
    })
    .await
    .map_err(|e| AppError::Internal(format!("Reading the environment failed: {e}")))
}

/// The open environment with every item, its cost and the totals; the first read after a change scans.
#[tauri::command]
pub async fn get_environment(app: AppHandle) -> AppResult<Environment> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let core_tokens = state.settings.get().core_tokens;
        state
            .environment
            .environment(&state.claude, state.mcp.as_ref(), core_tokens)
    })
    .await
    .map_err(|e| AppError::Internal(format!("Scanning the environment failed: {e}")))
}

/// Opens the project folder at `path` in the open profile; `None` closes the project.
#[tauri::command]
pub fn select_project(app: AppHandle, path: Option<PathBuf>) -> AppResult<()> {
    let project = path.as_deref().map(existing_folder).transpose()?;
    let profile = app.state::<AppState>().environment.selection().profile;
    lifecycle::open(&app, Selection { profile, project })
}

/// Opens the profile in the folder at `path`, keeping the open project.
#[tauri::command]
pub fn select_profile(app: AppHandle, path: PathBuf) -> AppResult<()> {
    let profile = existing_folder(&path)?;
    let project = app.state::<AppState>().environment.selection().project;
    lifecycle::open(&app, Selection { profile, project })
}

/// Opens the profile in the folder `profile` with the project folder `project` (`None`: no project) at once,
/// to show what an operation put elsewhere.
#[tauri::command]
pub fn select_environment(
    app: AppHandle,
    profile: PathBuf,
    project: Option<PathBuf>,
) -> AppResult<()> {
    let profile = existing_folder(&profile)?;
    let project = project.as_deref().map(existing_folder).transpose()?;
    lifecycle::open(&app, Selection { profile, project })
}

/// Every profile, the Default one first.
#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> Vec<ProfileInfo> {
    profiles::discover(&state.claude, &state.recents.get().profiles)
        .iter()
        .map(|profile| ProfileInfo::new(&state.claude, profile))
        .collect()
}

/// The recent projects that still exist, most recent first.
#[tauri::command]
pub fn recent_projects(state: State<'_, AppState>) -> Vec<ProjectInfo> {
    selection::recent_projects(&state.claude, &state.recents.get())
}

/// Scans again, `claude mcp list` included.
#[tauri::command]
pub fn reload_environment(app: AppHandle) {
    lifecycle::reload(&app);
}

/// The page command that asks whether to discard unsaved changes, then runs Open Project… again.
const CONFIRM_OPEN_PROJECT: &str = "editor.confirmOpenProject";

/// The folder panel; the chosen folder opens as the project. Debug builds start in the demo world's projects.
/// With unsaved changes in the window, the page asks first.
async fn choose_project(app: AppHandle) -> AppResult<()> {
    if app.state::<AppState>().editing.unsaved() {
        window::run_page_command(&app, CONFIRM_OPEN_PROJECT);
        return Ok(());
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Open Project");
    if let Some(world) = app.state::<AppState>().claude.world_root() {
        dialog = dialog.set_directory(world.join("projects"));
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
    select_project(app, Some(path))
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
}
