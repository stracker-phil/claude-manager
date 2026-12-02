//! `ui.json`: how the main window was left (sidebar shown or hidden, its mode and selection, the selected row, the
//! list's filter and sort, the pane widths), restored on the next start. A field of the wrong shape loads as its default (ADR 0013).

use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::json_store::JsonStore;
use super::lenient::lenient;
use super::panes::{PaneLayout, PaneWidths};
use crate::error::{AppError, AppResult};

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

/// `ui.json`: the main window's state as the page saves it, and the review's layout and the pane widths beside it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
struct UiFile {
    #[serde(flatten)]
    state: UiState,
    #[serde(deserialize_with = "lenient", skip_serializing_if = "Option::is_none")]
    review_layout: Option<ReviewLayout>,
    #[serde(deserialize_with = "lenient", skip_serializing_if = "Option::is_none")]
    pane_widths: Option<PaneWidths>,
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
        self.store
            .update(|file| {
                let before = file.state.clone();
                edit(&mut file.state);
                file.state != before
            })
            .map_err(AppError::from)
    }

    pub fn review_layout(&self) -> ReviewLayout {
        self.store
            .read(|file| file.review_layout.unwrap_or_default())
    }

    /// The pane widths as they were left (within their limits), with the limits.
    pub fn pane_layout(&self) -> PaneLayout {
        PaneLayout::new(self.store.read(|file| file.pane_widths.unwrap_or_default()))
    }

    /// Saves the pane widths, each brought within its limits; the layout as saved.
    pub fn set_pane_widths(&self, widths: PaneWidths) -> AppResult<PaneLayout> {
        let layout = PaneLayout::new(widths);
        self.store.update(|file| {
            let changed = file.pane_widths != Some(layout.widths);
            file.pane_widths = Some(layout.widths);
            changed
        })?;
        Ok(layout)
    }

    /// Saves the review's layout; whether it changed.
    pub fn set_review_layout(&self, layout: ReviewLayout) -> AppResult<bool> {
        self.store
            .update(|file| {
                let changed = file.review_layout != Some(layout);
                file.review_layout = Some(layout);
                changed
            })
            .map_err(AppError::from)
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

    #[test]
    fn saving_into_a_folder_that_refuses_files_is_an_io_error_and_the_old_state_stays() {
        use crate::error::ErrorKind;
        use crate::test_support::ReadOnlyFolder;

        let dir = temp_config_dir();
        let store = UiStore::open(dir.path());
        store.update(|ui| ui.sidebar_hidden = true).unwrap();
        let _locked = ReadOnlyFolder::lock(dir.path());

        let err = store.update(|ui| ui.sidebar_hidden = false).unwrap_err();

        assert_eq!(err.kind(), ErrorKind::Io);
        assert!(store.get().sidebar_hidden);
        assert!(UiStore::open(dir.path()).get().sidebar_hidden);
    }

    fn widths(sidebar: u32, list: u32) -> PaneWidths {
        PaneWidths { sidebar, list }
    }

    #[test]
    fn the_panes_start_at_their_default_widths_with_their_limits() {
        let dir = temp_config_dir();

        let layout = UiStore::open(dir.path()).pane_layout();

        assert_eq!(layout.widths, widths(248, 420));
        assert_eq!(
            serde_json::to_value(layout).unwrap(),
            serde_json::json!({
                "widths": { "sidebar": 248, "list": 420 },
                "sidebar": { "min": 200, "max": 360, "default": 248 },
                "list": { "min": 300, "max": 640, "default": 420 },
            })
        );
        assert!(!dir.path().join("ui.json").exists());
    }

    #[test]
    fn setting_the_pane_widths_clamps_them_and_returns_what_was_saved() {
        for (asked, expected) in [
            (widths(300, 500), widths(300, 500)),
            (widths(10, 10), widths(200, 300)),
            (widths(5_000, 5_000), widths(360, 640)),
            (widths(200, 640), widths(200, 640)),
        ] {
            let dir = temp_config_dir();
            let store = UiStore::open(dir.path());

            let layout = store.set_pane_widths(asked).unwrap();

            assert_eq!(layout.widths, expected, "{asked:?}");
            assert_eq!(store.pane_layout(), layout, "{asked:?}");
        }
    }

    #[test]
    fn pane_widths_persist_across_a_reopen_under_pane_widths() {
        let dir = temp_config_dir();
        UiStore::open(dir.path())
            .set_pane_widths(widths(300, 500))
            .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).pane_layout().widths,
            widths(300, 500)
        );
        assert_eq!(
            saved_file(dir.path())["paneWidths"],
            serde_json::json!({ "sidebar": 300, "list": 500 })
        );
    }

    #[test]
    fn a_file_without_pane_widths_loads_the_defaults_and_keeps_its_state() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"sidebarHidden":true,"sidebarMode":"files"}"#,
        )
        .unwrap();
        let store = UiStore::open(dir.path());

        assert_eq!(store.pane_layout().widths, widths(248, 420));
        assert!(store.get().sidebar_hidden);
    }

    #[test]
    fn pane_widths_of_the_wrong_shape_load_as_the_defaults_and_the_state_stays() {
        let dir = temp_config_dir();

        for bad in [r#""wide""#, "7", "null", "true"] {
            fs::write(
                dir.path().join("ui.json"),
                format!(r#"{{"sidebarHidden":true,"paneWidths":{bad}}}"#),
            )
            .unwrap();

            let store = UiStore::open(dir.path());

            assert_eq!(store.pane_layout().widths, widths(248, 420), "{bad}");
            assert!(store.get().sidebar_hidden, "{bad}");
        }
    }

    #[test]
    fn a_pane_width_of_the_wrong_shape_loads_as_its_default_and_the_other_stays() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"paneWidths":{"sidebar":"wide","list":500}}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).pane_layout().widths,
            widths(248, 500)
        );
    }

    #[test]
    fn saved_widths_outside_the_limits_read_back_within_them() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("ui.json"),
            r#"{"paneWidths":{"sidebar":1,"list":9999}}"#,
        )
        .unwrap();

        assert_eq!(
            UiStore::open(dir.path()).pane_layout().widths,
            widths(200, 640)
        );
    }

    #[test]
    fn setting_the_pane_widths_leaves_the_other_fields_unchanged() {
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

        store.set_pane_widths(widths(300, 500)).unwrap();
        store.update(|ui| ui.sidebar_hidden = true).unwrap();

        let reopened = UiStore::open(dir.path());
        assert_eq!(
            reopened.get(),
            UiState {
                sidebar_hidden: true,
                ..saved
            }
        );
        assert_eq!(reopened.review_layout(), ReviewLayout::SideBySide);
        assert_eq!(reopened.pane_layout().widths, widths(300, 500));
    }
}
