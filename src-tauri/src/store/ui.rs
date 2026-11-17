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

/// The sidebar's selected row: the environment overview, the session preview, All Items (All Locations in Files
/// mode), or a group of the mode (a source, a type or a location, by its key).
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SidebarSelection {
    Environment,
    SessionPreview,
    /// Everything the mode lists, grouped by the other dimension.
    #[default]
    All,
    Group {
        key: String,
    },
}

/// How the review shows a change.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ReviewLayout {
    #[default]
    Inline,
    SideBySide,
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

/// `ui.json`: the main window's state as the page saves it, and the review's layout beside it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
struct UiFile {
    #[serde(flatten)]
    state: UiState,
    #[serde(deserialize_with = "lenient", skip_serializing_if = "Option::is_none")]
    review_layout: Option<ReviewLayout>,
}

pub struct UiStore {
    store: JsonStore<UiFile>,
}

impl UiStore {
    pub fn open(dir: &Path) -> Self {
        Self {
            store: JsonStore::open(dir.join(UI_FILE)),
        }
    }

    pub fn get(&self) -> UiState {
        self.store.read(|file| file.state.clone())
    }

    /// Applies `edit` and saves it; whether anything changed.
    pub fn update(&self, edit: impl FnOnce(&mut UiState)) -> AppResult<bool> {
        self.store.update(|file| {
            let before = file.state.clone();
            edit(&mut file.state);
            file.state != before
        })
    }

    pub fn review_layout(&self) -> ReviewLayout {
        self.store
            .read(|file| file.review_layout.unwrap_or_default())
    }

    /// Saves the review's layout; whether it changed.
    pub fn set_review_layout(&self, layout: ReviewLayout) -> AppResult<bool> {
        self.store.update(|file| {
            let changed = file.review_layout != Some(layout);
            file.review_layout = Some(layout);
            changed
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use std::fs;

    #[test]
    fn a_new_store_shows_the_sidebar_listed_by_source_with_all_items_selected() {
        let dir = temp_config_dir();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: false,
                sidebar_mode: SidebarMode::Sources,
                sidebar_selection: SidebarSelection::All,
                selected: None,
                every_session_only: false,
                sort_by_cost: false,
            }
        );
    }

    #[test]
    fn the_selections_serialize_with_a_kind_tag() {
        for (selection, expected) in [
            (SidebarSelection::All, serde_json::json!({ "kind": "all" })),
            (
                SidebarSelection::Environment,
                serde_json::json!({ "kind": "environment" }),
            ),
            (
                SidebarSelection::SessionPreview,
                serde_json::json!({ "kind": "sessionPreview" }),
            ),
            (
                SidebarSelection::Group { key: "user".into() },
                serde_json::json!({ "kind": "group", "key": "user" }),
            ),
        ] {
            assert_eq!(
                serde_json::to_value(&selection).unwrap(),
                expected,
                "{selection:?}"
            );
        }
    }

    #[test]
    fn a_saved_file_from_before_all_items_still_loads() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarHidden":true,"sidebarMode":"types","sidebarSelection":{"kind":"environment"},"selected":"user/rule/a","everySessionOnly":false,"sortByCost":false}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get(),
            UiState {
                sidebar_hidden: true,
                sidebar_mode: SidebarMode::Types,
                sidebar_selection: SidebarSelection::Environment,
                selected: Some("user/rule/a".into()),
                every_session_only: false,
                sort_by_cost: false,
            }
        );
    }

    #[test]
    fn a_saved_all_selection_loads_back() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarSelection":{"kind":"all"}}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).get().sidebar_selection,
            SidebarSelection::All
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

    fn saved_file(dir: &Path) -> serde_json::Value {
        serde_json::from_slice(&fs::read(dir.join("ui.json")).unwrap()).unwrap()
    }

    #[test]
    fn the_review_shows_inline_until_a_layout_is_saved() {
        let dir = temp_config_dir();

        assert_eq!(
            UiStore::open(dir.path()).review_layout(),
            ReviewLayout::Inline
        );
        assert!(!dir.path().join("ui.json").exists());
    }

    #[test]
    fn the_review_layout_round_trips_through_a_reopen() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());

        assert_eq!(store.set_review_layout(ReviewLayout::SideBySide), Ok(true));

        assert_eq!(
            UiStore::open(dir.path()).review_layout(),
            ReviewLayout::SideBySide
        );
        assert_eq!(saved_file(dir.path())["reviewLayout"], "sideBySide");
    }

    #[test]
    fn setting_the_review_layout_reports_whether_it_changed() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());

        assert_eq!(store.set_review_layout(ReviewLayout::SideBySide), Ok(true));
        assert_eq!(store.set_review_layout(ReviewLayout::SideBySide), Ok(false));
        assert_eq!(store.set_review_layout(ReviewLayout::Inline), Ok(true));
        assert_eq!(store.review_layout(), ReviewLayout::Inline);
    }

    #[test]
    fn saving_the_window_state_keeps_the_review_layout_and_the_other_way_round() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());
        store.set_review_layout(ReviewLayout::SideBySide).unwrap();

        store.update(|ui| ui.sidebar_hidden = true).unwrap();

        assert_eq!(store.review_layout(), ReviewLayout::SideBySide);
        assert!(store.get().sidebar_hidden);

        store.set_review_layout(ReviewLayout::Inline).unwrap();

        assert!(UiStore::open(dir.path()).get().sidebar_hidden);
    }

    #[test]
    fn setting_the_review_layout_leaves_the_window_state_unchanged() {
        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());
        let saved = UiState {
            sidebar_mode: SidebarMode::Files,
            selected: Some("file:/demo/a.md".into()),
            sort_by_cost: true,
            ..UiState::default()
        };
        store.update(|ui| *ui = saved.clone()).unwrap();

        store.set_review_layout(ReviewLayout::SideBySide).unwrap();

        assert_eq!(UiStore::open(dir.path()).get(), saved);
    }

    #[test]
    fn a_review_layout_of_the_wrong_shape_loads_as_inline_and_the_state_stays() {
        let dir = temp_config_dir();

        for bad in [r#""diagonal""#, "7", "null", r#"{"a":1}"#] {
            fs::write(
                dir.path().join("ui.json"),
                format!(r#"{{"sidebarHidden":true,"reviewLayout":{bad}}}"#),
            )
            .unwrap();

            let store = UiStore::open(dir.path());

            assert_eq!(store.review_layout(), ReviewLayout::Inline, "{bad}");
            assert!(store.get().sidebar_hidden, "{bad}");
        }
    }

    #[test]
    fn a_file_without_a_review_layout_keeps_its_window_state() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarHidden":true,"sidebarMode":"files"}"#,
        )
        .unwrap();
        let store = UiStore::open(dir.path());

        store.set_review_layout(ReviewLayout::SideBySide).unwrap();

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
    fn the_review_layouts_serialize_in_camel_case() {
        assert_eq!(
            serde_json::to_value([ReviewLayout::Inline, ReviewLayout::SideBySide]).unwrap(),
            serde_json::json!(["inline", "sideBySide"])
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
