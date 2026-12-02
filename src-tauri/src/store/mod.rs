//! Files in the config folder: private (0700 folders, 0600 files), app data through `JsonStore`
//! (ADR 0012, ADR 0013): `settings.json` and `keybindings.json` (`settings`), `recents.json` (`recents`),
//! `recent-items.json` (`recent_items`), `ui.json` (`ui`, its pane widths in `panes`), `environment.json` (`open_environment`).

pub mod open_environment;
pub mod panes;
pub mod recent_items;
pub mod recents;
pub mod settings;
pub mod ui;

pub use burrow_core::fs::create_private_dir;
pub use burrow_core::{json_file, json_store, lenient};
