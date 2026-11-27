//! The menu bar (App, File, Edit, View, Go, List, Preview, Item, Window, Help). Every custom item's id is the command it runs; `page:<id>`
//! items run the main window's own commands. File → Open Recent and Profile, Go → Source and Location and the
//! Preview menu's sources follow the open environment (`lists`, `follow`, `preview`). The standard items (About, Services, Hide, the Edit items, Minimize,
//! Enter Full Screen) are macOS's own. Plain-letter keys stay off the menu items, so they never take a typed
//! letter from a text field (ADR 0033).
//!
//! The bar is built once and then updated in place; it is built again only when its keys change (ADR 0032).

mod build;
pub mod catalog;
mod follow;
pub mod hints;
mod items;
pub mod keys;
mod lists;
pub mod palette;
mod preview;
pub mod shortcuts;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuItemKind};
use tauri::{AppHandle, Manager, Wry};

use crate::bus::{self, CommandStatus};
use crate::lock::MutexExt;
use crate::state::AppState;
use crate::store::settings::Shortcuts;

pub use build::build;
pub use follow::follow_environment;
pub use items::*;
pub use lists::MenuLists;
pub use preview::show_preview_sources;

/// Whether the menu items' keys are off while Settings → Shortcuts records one.
#[derive(Default)]
pub struct MenuKeys {
    paused: AtomicBool,
    /// The keys and pause state the shown menu bar was built with; held during a rebuild, so one runs at a
    /// time and the last one reads the latest keys.
    built: Mutex<Option<(Shortcuts, bool)>>,
}

impl MenuKeys {
    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }
}

/// Builds the menu bar and puts it up; once, at startup.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let keys = app.state::<MenuKeys>();
    let mut built = keys.built.lock_unpoisoned();
    let now = built_with(app, &keys);
    app.set_menu(build(app)?)?;
    *built = Some(now);
    Ok(())
}

/// Shows the current state in the menu bar: new keys build it again, anything else sets each item's enabled
/// state in place, as a rebuild makes macOS redraw every menu title.
/// Queued on the main thread (`refresh_now`).
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    if let Err(e) = app.run_on_main_thread(move || refresh_now(&handle)) {
        log::warn!("Couldn't queue the menu bar's update: {e}");
    }
}

/// On the main thread only: every menu change waits for that thread, and holding `MenuKeys::built` meanwhile on
/// another one deadlocks with a command there that refreshes too.
fn refresh_now(app: &AppHandle) {
    let keys = app.state::<MenuKeys>();
    let mut built = keys.built.lock_unpoisoned();
    let now = built_with(app, &keys);
    if let Some(menu) = app.menu()
        && built.as_ref() == Some(&now)
    {
        if let Err(e) = update(app, &menu) {
            log::warn!("Couldn't update the menu bar: {e}");
        }
        return;
    }
    match build(app).and_then(|menu| app.set_menu(menu)) {
        Ok(_) => *built = Some(now),
        Err(e) => log::warn!("Couldn't rebuild the menu bar: {e}"),
    }
}

fn built_with(app: &AppHandle, keys: &MenuKeys) -> (Shortcuts, bool) {
    let shortcuts = app.state::<AppState>().settings.get().shortcuts;
    (shortcuts, keys.paused())
}

/// Sets every item's enabled state as the bus says.
fn update(app: &AppHandle, menu: &Menu<Wry>) -> tauri::Result<()> {
    let registry = app.state::<bus::Commands>();
    let commands = registry.available(app);
    let mut pending = menu.items()?;
    while let Some(item) = pending.pop() {
        match item {
            MenuItemKind::Submenu(submenu) => pending.extend(submenu.items()?),
            MenuItemKind::MenuItem(item) => {
                let id = item.id().as_ref();
                if commands.knows(id) {
                    item.set_enabled(commands.is_enabled(id))?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Takes the menu items' keys off while a key is being recorded, and puts them back after.
#[tauri::command]
pub fn pause_menu_keys(app: AppHandle, paused: bool) {
    let keys = app.state::<MenuKeys>();
    if keys.paused.swap(paused, Ordering::Relaxed) != paused {
        refresh(&app);
    }
}

/// Runs the command a clicked item names; ids the bus doesn't know are ignored.
pub fn clicked(app: &AppHandle, id: &str) {
    if app.state::<bus::Commands>().knows(id) {
        bus::spawn(app, id);
    }
}
