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

use burrow_core::bus::CommandStatus;
use burrow_tauri::menu::{MenuBar, MenuSpec, Plan, plan};
use tauri::{AppHandle, Manager, WindowEvent};

use crate::bus::{self, Bus};
use crate::state::AppState;

pub use follow::follow_environment;
pub use items::*;
pub use lists::MenuLists;

/// Keeps the menu bar, which reads the owner's keys from the settings; call it once `AppState` is managed.
pub fn manage(app: &AppHandle) {
    let handle = app.clone();
    app.manage(
        MenuBar::new().with_keys(move || handle.state::<AppState>().settings.get().shortcuts),
    );
}

/// Runs `make_plan` on the current menus and command states.
fn with_menus(
    app: &AppHandle,
    make_plan: impl FnOnce(&[MenuSpec], &dyn CommandStatus) -> Plan,
) -> Plan {
    let state = app.state::<AppState>();
    let menus = bar::menus(&app.state::<MenuLists>().all(), &state.preview.layers());
    make_plan(&menus, &app.state::<Bus>().available(app))
}

/// The menus with the owner's keys, for the palette, Settings and the CLI: the keys stay on while Settings records
/// a shortcut.
pub fn plan_now(app: &AppHandle) -> Plan {
    let shortcuts = app.state::<AppState>().settings.get().shortcuts;
    with_menus(app, |menus, commands| plan(menus, commands, &shortcuts))
}

/// Shows the current state in the menu bar; the bar itself changes on the main thread.
pub fn refresh(app: &AppHandle) {
    let bar = app.state::<MenuBar>();
    let turn = bar.begin();
    let plan = with_menus(app, |menus, commands| bar.plan(menus, commands));
    bar.show(app, turn, plan);
}

/// Takes the menu items' keys off while a key is being recorded, and puts them back after.
#[tauri::command]
pub fn pause_menu_keys(app: AppHandle, paused: bool) {
    if app.state::<MenuBar>().pause_keys(paused) {
        refresh(&app);
    }
}

/// Puts the keys back when the window recording one loses the focus or closes without saying it is done.
pub fn wake_keys_on(app: &AppHandle, event: &WindowEvent) {
    if app.state::<MenuBar>().wake_keys_on(event) {
        refresh(app);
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
