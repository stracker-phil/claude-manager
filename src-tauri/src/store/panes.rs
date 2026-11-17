//! The main window's pane widths in `ui.json`: the sidebar's and the list's, each kept within its limits.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use super::lenient::lenient_or;

/// The sidebar's and the list's widths in points, as dragged; the detail takes the rest.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", default)]
pub struct PaneWidths {
    #[serde(deserialize_with = "lenient_sidebar")]
    pub sidebar: u32,
    #[serde(deserialize_with = "lenient_list_width")]
    pub list: u32,
}

/// A sidebar width of the wrong shape loads as the default width, not 0 (which the limits would raise to the minimum).
fn lenient_sidebar<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    lenient_or(deserializer, SIDEBAR_WIDTHS.default)
}

/// A list width of the wrong shape loads as the default width.
fn lenient_list_width<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    lenient_or(deserializer, LIST_WIDTHS.default)
}

impl Default for PaneWidths {
    fn default() -> Self {
        Self {
            sidebar: SIDEBAR_WIDTHS.default,
            list: LIST_WIDTHS.default,
        }
    }
}

impl PaneWidths {
    /// Each width within its limits.
    pub fn clamped(self) -> Self {
        Self {
            sidebar: SIDEBAR_WIDTHS.clamp(self.sidebar),
            list: LIST_WIDTHS.clamp(self.list),
        }
    }
}

/// How narrow and wide a pane may be dragged, and the width a double-click on its edge resets it to.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct WidthLimits {
    pub min: u32,
    pub max: u32,
    pub default: u32,
}

impl WidthLimits {
    fn clamp(self, width: u32) -> u32 {
        width.clamp(self.min, self.max)
    }
}

const SIDEBAR_WIDTHS: WidthLimits = WidthLimits {
    min: 200,
    max: 360,
    default: 248,
};
const LIST_WIDTHS: WidthLimits = WidthLimits {
    min: 300,
    max: 640,
    default: 420,
};

/// The pane widths with their limits, for the drag handles.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PaneLayout {
    pub widths: PaneWidths,
    pub sidebar: WidthLimits,
    pub list: WidthLimits,
}

impl PaneLayout {
    pub(super) fn new(widths: PaneWidths) -> Self {
        Self {
            widths: widths.clamped(),
            sidebar: SIDEBAR_WIDTHS,
            list: LIST_WIDTHS,
        }
    }
}
