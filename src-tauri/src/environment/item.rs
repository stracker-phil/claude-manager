//! An item as the environment lists it: what rows need, with its cost and whether it loads.

use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::Cost;
use crate::scan::{Item, ItemType, Source};

/// Whether an item loads in this environment.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ItemState {
    Active,
    /// A same-named item of a source that wins loads instead (`shadowed_by`).
    Shadowed,
    /// A server of the project's `.mcp.json` the owner hasn't approved in Claude Code.
    NeedsApproval,
    /// An output style other than the one the settings choose.
    InactiveStyle,
    /// A connector `claude mcp list` didn't report connected (needs sign-in, failed, pending); `state_reason` says
    /// which.
    Unavailable,
    /// A connector switched off for the project in `/mcp`.
    Disabled,
    /// An item of a plugin that is turned off.
    PluginDisabled,
}

impl ItemState {
    /// Claude Code doesn't start it at all here, so it has no cost to show (unlike a shadowed item, which would
    /// cost what it shows if it won).
    pub fn is_off(self) -> bool {
        matches!(
            self,
            Self::Unavailable | Self::Disabled | Self::PluginDisabled
        )
    }
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct EnvItem {
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub source: Source,
    /// `User`, `Project (Only You)`, a plugin's name.
    pub source_label: String,
    pub name: String,
    pub slug: String,
    pub path: Option<PathBuf>,
    pub description: String,
    /// A rule's globs; empty means every session.
    pub paths: Vec<String>,
    pub read_only: bool,
    pub notice: Option<String>,
    pub origin: Option<String>,
    #[ts(type = "number | null")]
    pub modified: Option<i64>,
    /// What it costs when it loads; it counts towards the totals only while `Active`.
    pub cost: Cost,
    pub state: ItemState,
    /// The id of the item that wins over this one.
    pub shadowed_by: Option<String>,
    /// Why it is off, for the states whose reason the item itself holds (`Unavailable`, `Disabled`,
    /// `PluginDisabled`).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub state_reason: Option<String>,
}

/// The item a file stands for: a settings file for itself (not its hooks), a file of one item for that item.
pub fn file_item<'a>(items: &[&'a EnvItem]) -> Option<&'a EnvItem> {
    items
        .iter()
        .find(|item| item.item_type == ItemType::Settings)
        .or(items.first().filter(|_| items.len() == 1))
        .copied()
}

impl EnvItem {
    pub fn new(item: &Item, cost: Cost, state: ItemState, shadowed_by: Option<String>) -> Self {
        Self {
            id: item.id.clone(),
            item_type: item.item_type,
            source: item.source.clone(),
            source_label: item.source.label(),
            name: item.name.clone(),
            slug: item.slug.clone(),
            path: item.path.clone(),
            description: item.description.clone(),
            paths: item.paths.clone(),
            read_only: item.read_only,
            notice: item.notice.clone(),
            origin: item.origin.clone(),
            modified: item.modified,
            cost,
            state,
            shadowed_by,
            state_reason: None,
        }
    }

    /// It loads and costs something in every session.
    pub fn loads_every_session(&self) -> bool {
        self.state == ItemState::Active && self.cost.every_session > 0
    }
}
