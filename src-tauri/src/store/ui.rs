//! `ui.json`: how the main window was left (sidebar shown or hidden, its mode and selection, the selected row, the
//! list's filter and sort), restored on the next start. A field of the wrong shape loads as its default (ADR 0013).

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::json_store::JsonStore;
use super::lenient::lenient;
use crate::error::AppResult;

const UI_FILE: &str = "ui.json";

/// What the sidebar lists items by.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "lowercase")]
pub enum SidebarMode {
    #[default]
    Sources,
    Types,
    Files,
}

/// The sidebar's selected row: the environment overview, the session preview, or a group of the mode (a source,
/// a type or a location, by its key).
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SidebarSelection {
    #[default]
    Environment,
    SessionPreview,
    Group {
        key: String,
    },
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", default)]
pub struct UiState {
    #[serde(deserialize_with = "lenient")]
    pub sidebar_hidden: bool,
    #[serde(deserialize_with = "lenient")]
    pub sidebar_mode: SidebarMode,
    #[serde(deserialize_with = "lenient")]
    pub sidebar_selection: SidebarSelection,
    /// The selected list row's id (an item id, or `file:<path>` in Files mode).
    #[serde(deserialize_with = "lenient")]
    pub selected: Option<String>,
    /// The list shows only what loads into every session.
    #[serde(deserialize_with = "lenient")]
    pub every_session_only: bool,
    /// The list is one flat list, most expensive first.
    #[serde(deserialize_with = "lenient")]
    pub sort_by_cost: bool,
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
    fn a_new_store_shows_the_sidebar_listed_by_source_on_the_overview() {
        let dir = temp_config_dir();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: false,
                sidebar_mode: SidebarMode::Sources,
                sidebar_selection: SidebarSelection::Environment,
                selected: None,
                every_session_only: false,
                sort_by_cost: false,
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
                ..UiState::default()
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
                sidebar_mode: SidebarMode::Files,
                ..UiState::default()
            }
        );
    }

    #[test]
    fn the_new_fields_load_leniently_one_by_one() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarSelection":{"kind":"group","key":"skill"},"selected":7,"everySessionOnly":true,"sortByCost":"yes"}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_selection: SidebarSelection::Group {
                    key: "skill".into()
                },
                selected: None,
                every_session_only: true,
                ..UiState::default()
            }
        );

        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarSelection":{"kind":"nowhere"},"selected":"rule:a","sortByCost":true}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                selected: Some("rule:a".into()),
                sort_by_cost: true,
                ..UiState::default()
            }
        );
    }

    #[test]
    fn every_field_round_trips_through_a_reopen() {
        let dir = temp_config_dir();
        let saved = UiState {
            sidebar_hidden: true,
            sidebar_mode: SidebarMode::Types,
            sidebar_selection: SidebarSelection::SessionPreview,
            selected: Some("file:/demo/a.md".into()),
            every_session_only: true,
            sort_by_cost: true,
        };
        UiStore::open(dir.path())
            .update(|ui| *ui = saved.clone())
            .unwrap();

        assert_eq!(UiStore::open(dir.path()).get(), saved);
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
                ..UiState::default()
            }
        );
    }

    #[test]
    fn the_file_uses_camel_case_fields_and_lowercase_modes() {
        let dir = temp_config_dir();
        UiStore::open(dir.path())
            .update(|ui| {
                ui.sidebar_mode = SidebarMode::Types;
                ui.sidebar_selection = SidebarSelection::Group {
                    key: "skill".into(),
                };
            })
            .unwrap();

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("ui.json")).unwrap()).unwrap();
        assert_eq!(
            saved,
            serde_json::json!({
                "sidebarHidden": false,
                "sidebarMode": "types",
                "sidebarSelection": { "kind": "group", "key": "skill" },
                "selected": null,
                "everySessionOnly": false,
                "sortByCost": false
            })
        );
    }
}
