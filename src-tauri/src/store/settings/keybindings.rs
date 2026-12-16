//! `keybindings.json` on Burrow's `KeybindingsStore`: the owner's key per command id, `null` for a command left
//! without one. Entries that are no key or have no command are dropped on load, keys are kept in Burrow's stored
//! form (`Mod+Shift+K`), and a file that is no JSON object is moved aside (ADR 0013). A menu item's key equal to its
//! default (the menu table) drops the override.

use std::path::{Path, PathBuf};

use burrow_core::keybindings::{KeyDefaults, KeyEdit, KeybindingsStore};

use super::Shortcuts;
use crate::error::AppResult;
use crate::menu::menu_items;

pub(super) const KEYBINDINGS_FILE: &str = "keybindings.json";

pub(super) struct Keybindings {
    store: KeybindingsStore,
    defaults: KeyDefaults,
}

impl Keybindings {
    /// The keys saved in `dir`, and where a broken file was moved at launch.
    pub(super) fn open(dir: &Path) -> (Self, Option<PathBuf>) {
        let store = KeybindingsStore::open_known(dir.join(KEYBINDINGS_FILE), &[], |_| true);
        let moved_to = super::moved_aside_to(store.loaded());
        let keybindings = Self {
            store,
            defaults: menu_defaults(),
        };
        (keybindings, moved_to)
    }

    /// A store that never touches the disk, without overrides.
    #[cfg(test)]
    pub(super) fn in_memory() -> Self {
        Self {
            store: KeybindingsStore::in_memory(Shortcuts::default()),
            defaults: menu_defaults(),
        }
    }

    pub(super) fn get(&self) -> Shortcuts {
        self.store.overrides()
    }

    /// Applies and saves `edit`; whether the keys changed. Blocks on the disk.
    pub(super) fn apply(&self, edit: &KeyEdit) -> AppResult<bool> {
        Ok(self.store.apply(edit, &self.defaults)?)
    }
}

/// Every menu item's default key, the table a key equal to its default is measured against.
fn menu_defaults() -> KeyDefaults {
    KeyDefaults::new(menu_items().map(|(_, item)| (item.command, item.accelerator)))
}
