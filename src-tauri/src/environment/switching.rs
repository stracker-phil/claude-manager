//! Switching the environment from the menu bar and the palette: File → Open Recent, Close Project and Profile.
//! With unsaved changes in the window the page asks first (`editor.confirmSwitch`), then continues the switch.

use std::path::Path;

use tauri::{AppHandle, Manager};

use super::commands::existing_folder;
use super::lifecycle;
use super::selection::Selection;
use crate::bus::{Command, CommandBus};
use crate::error::AppResult;
use crate::lock::MutexExt;
use crate::state::AppState;
use crate::window;

pub const CLOSE_PROJECT_COMMAND: &str = "project:close";
/// `project:select:<folder>`: a recent project in the open profile.
pub const PROJECT_PREFIX: &str = "project:select:";
/// `profile:select:<folder>`: a profile, keeping the open project.
pub const PROFILE_PREFIX: &str = "profile:select:";
const CONTINUE_COMMAND: &str = "environment:continueSwitch";
/// The page command that asks whether to discard unsaved changes, then runs `environment:continueSwitch`.
const CONFIRM_SWITCH: &str = "editor.confirmSwitch";

fn switch(app: &AppHandle, selection: Selection) -> AppResult<()> {
    let state = app.state::<AppState>();
    if state.editing.unsaved() {
        *state.pending_switch.lock_unpoisoned() = Some(selection);
        window::run_page_command(app, CONFIRM_SWITCH);
        return Ok(());
    }
    lifecycle::open(app, selection)
}

fn open_selection(app: &AppHandle) -> Selection {
    app.state::<AppState>().environment.selection()
}

fn select_project(app: &AppHandle, folder: &str) -> AppResult<()> {
    let project = existing_folder(Path::new(folder))?;
    let profile = open_selection(app).profile;
    switch(
        app,
        Selection {
            profile,
            project: Some(project),
        },
    )
}

fn select_profile(app: &AppHandle, folder: &str) -> AppResult<()> {
    let profile = existing_folder(Path::new(folder))?;
    let project = open_selection(app).project;
    switch(app, Selection { profile, project })
}

fn close_project(app: &AppHandle) -> AppResult<()> {
    let profile = open_selection(app).profile;
    switch(
        app,
        Selection {
            profile,
            project: None,
        },
    )
}

pub fn register(bus: &mut CommandBus<AppHandle>) {
    bus.add(
        Command::new(CLOSE_PROJECT_COMMAND, "Close Project")
            .help("Close the project; only the profile's items load")
            .enabled_when(|app: &AppHandle| open_selection(app).project.is_some())
            .run(|app| async move { close_project(&app) }),
    );
    bus.add_family(
        Command::new(PROJECT_PREFIX, "Open Recent Project")
            .help("Open a project folder in the open profile")
            .hidden()
            .family("<folder>")
            .run(|app, folder| async move { select_project(&app, &folder) }),
    );
    bus.add_family(
        Command::new(PROFILE_PREFIX, "Switch Profile")
            .help("Open a profile's config folder, keeping the open project")
            .hidden()
            .family("<folder>")
            .run(|app, folder| async move { select_profile(&app, &folder) }),
    );
    bus.add(
        Command::new(CONTINUE_COMMAND, "Continue Switching")
            .help("Open the environment a switch waited with until the page's unsaved changes were discarded")
            .hidden()
            .run(|app: AppHandle| async move {
                let pending = app.state::<AppState>().pending_switch.lock_unpoisoned().take();
                if let Some(selection) = pending {
                    lifecycle::open(&app, selection)?;
                }
                Ok(())
            }),
    );
}
