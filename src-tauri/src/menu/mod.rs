//! The menu bar (App, File, Edit, View, Go, List, Preview, Item, Window, Help), on Burrow's `menu`. Every custom
//! item's id is the command it runs; `page:<id>` items run the main window's own commands. File → Open Recent and
//! Profile, Go → Source and Location and the Preview menu's sources follow the open environment (`lists`, `follow`,
//! `preview`). The standard items (About, Services, Hide, the Edit items, Minimize, Enter Full Screen) are macOS's
//! own. Plain-letter keys stay off the menu items, so they never take a typed letter from a text field (ADR 0033).
//!
//! Every change is planned (`plan_now`) and shown through Burrow's `MenuBar`, which sets states in place, refills a
//! list's submenu and builds the bar again only when its items, labels or keys change (ADR 0032).

mod bar;
pub mod catalog;
mod follow;
pub mod hints;
mod items;
mod lists;
pub mod palette;
mod preview;
pub mod shortcuts;

use burrow_tauri::menu::{MenuBar, Plan, PlanOptions, plan_with};
use tauri::{AppHandle, Manager};

use crate::bus::{self, Bus};
use crate::state::AppState;

pub use follow::follow_environment;
pub use items::*;
pub use lists::MenuLists;

/// The menu bar as the bus, the owner's keys, the lists and the session preview make it now.
pub fn plan_now(app: &AppHandle, options: PlanOptions) -> Plan {
    let state = app.state::<AppState>();
    let shortcuts = state.settings.get().shortcuts;
    let menus = bar::menus(&app.state::<MenuLists>().all(), &state.preview.layers());
    let commands = app.state::<Bus>();
    plan_with(&menus, &commands.available(app), &shortcuts, options)
}

/// Shows the current state in the menu bar; the bar itself changes on the main thread.
pub fn refresh(app: &AppHandle) {
    let bar = app.state::<MenuBar>();
    let turn = bar.begin();
    let options = PlanOptions {
        keys_paused: bar.keys_paused(),
    };
    bar.show(app, turn, plan_now(app, options));
}

/// Takes the menu items' keys off while a key is being recorded, and puts them back after.
#[tauri::command]
pub fn pause_menu_keys(app: AppHandle, paused: bool) {
    if app.state::<MenuBar>().pause_keys(paused) {
        refresh(&app);
    }
}

/// Runs the command a clicked item names; a check item keeps the mark the bus gives it, and ids the bus doesn't
/// know are ignored.
pub fn clicked(app: &AppHandle, id: &str) {
    app.state::<MenuBar>().clicked(app, id);
    if app.state::<Bus>().knows(id) {
        bus::spawn(app, id);
    }
}
