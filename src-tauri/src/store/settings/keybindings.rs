//! `keybindings.json` on Burrow's `KeybindingsStore`: the owner's key per command id, `null` for a command left
//! without one. Entries that are no key or have no command are dropped on load, keys are kept in Burrow's stored
//! form (`Mod+Shift+K`), and a file that is no JSON object is moved aside (ADR 0013). A menu item's key equal to its
//! default (the menu table) drops the override.

use std::path::Path;

use burrow_core::keybindings::{KeyDefaults, KeyEdit, KeybindingsStore};

use super::Shortcuts;
use crate::error::AppResult;
use crate::menu::menu_items;

const KEYBINDINGS_FILE: &str = "keybindings.json";

pub(super) struct Keybindings {
    store: KeybindingsStore,
    defaults: KeyDefaults,
    /// The folder of a test store, removed with it.
    #[cfg(test)]
    _dir: Option<tempfile::TempDir>,
}

impl Keybindings {
    pub(super) fn open(dir: &Path) -> Self {
        Self {
            store: KeybindingsStore::open(dir.join(KEYBINDINGS_FILE), &[]),
            defaults: menu_defaults(),
            #[cfg(test)]
            _dir: None,
        }
    }

    /// A store in a folder of its own: Burrow's `KeybindingsStore` has no in-memory form.
    #[cfg(test)]
    pub(super) fn in_temp_dir() -> Self {
        let dir = crate::test_support::temp_config_dir();
        let mut keybindings = Self::open(dir.path());
        keybindings._dir = Some(dir);
        keybindings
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
