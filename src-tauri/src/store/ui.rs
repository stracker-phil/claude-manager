//! `ui.json`: how the main window was left (sidebar shown or hidden, its mode), restored on the next start.
//! A field of the wrong shape loads as its default (ADR 0013).

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::json_store::JsonStore;
use super::lenient::lenient;
use crate::error::AppResult;

const UI_FILE: &str = "ui.json";

/// What the sidebar lists items by (⌘1 / ⌘2 / ⌘3).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SidebarMode {
    #[default]
    Sources,
    Types,
    Files,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    #[serde(deserialize_with = "lenient")]
    pub sidebar_hidden: bool,
    #[serde(deserialize_with = "lenient")]
    pub sidebar_mode: SidebarMode,
}

pub struct UiStore {
    store: JsonStore<UiState>,
}

impl UiStore {
    pub fn open(dir: &Path) -> Self {
        Self {
            store: JsonStore::open(dir.join(UI_FILE)),
        }
    }

    pub fn get(&self) -> UiState {
        self.store.read(UiState::clone)
    }

    /// Applies `edit` and saves it; whether anything changed.
    pub fn update(&self, edit: impl FnOnce(&mut UiState)) -> AppResult<bool> {
        self.store.update(|ui| {
            let before = ui.clone();
            edit(ui);
            *ui != before
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use std::fs;

    #[test]
    fn a_new_store_shows_the_sidebar_listed_by_source() {
        let dir = temp_config_dir();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: false,
                sidebar_mode: SidebarMode::Sources,
            }
        );
    }

    #[test]
    fn a_field_of_the_wrong_shape_loads_as_its_default_and_the_others_stay() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarHidden":true,"sidebarMode":"sideways"}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: true,
                sidebar_mode: SidebarMode::Sources,
            }
        );

        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarHidden":"yes","sidebarMode":"files"}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: false,
                sidebar_mode: SidebarMode::Files,
            }
        );
    }

    #[test]
    fn update_reports_whether_anything_changed() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());

        assert_eq!(store.update(|ui| ui.sidebar_hidden = true), Ok(true));
        assert_eq!(store.update(|ui| ui.sidebar_hidden = true), Ok(false));
        assert_eq!(store.update(|_| {}), Ok(false));
        assert_eq!(
            store.update(|ui| ui.sidebar_mode = SidebarMode::Types),
            Ok(true)
        );
    }

    #[test]
    fn updates_persist_across_a_reopen() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());
        store
            .update(|ui| {
                ui.sidebar_hidden = true;
                ui.sidebar_mode = SidebarMode::Files;
            })
            .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: true,
                sidebar_mode: SidebarMode::Files,
            }
        );
    }

    #[test]
    fn the_file_uses_camel_case_fields_and_lowercase_modes() {
        let dir = temp_config_dir();
        UiStore::open(dir.path())
            .update(|ui| ui.sidebar_mode = SidebarMode::Types)
            .unwrap();

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("ui.json")).unwrap()).unwrap();
        assert_eq!(
            saved,
            serde_json::json!({ "sidebarHidden": false, "sidebarMode": "types" })
        );
    }
}
