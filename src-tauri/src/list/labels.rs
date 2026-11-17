//! Icons and notes of sources and types: the sidebar's tooltips and the list's group notes.

use super::Icon;
use crate::environment::Environment;
use crate::scan::{ItemType, Source};

pub fn type_icon(item_type: ItemType) -> Icon {
    match item_type {
        ItemType::ClaudeMd => Icon::ClaudeMd,
        ItemType::Rule => Icon::Rule,
        ItemType::Skill => Icon::Skill,
        ItemType::Agent => Icon::Agent,
        ItemType::Command => Icon::Command,
        ItemType::Hook => Icon::Hook,
        ItemType::McpServer => Icon::McpServer,
        ItemType::OutputStyle => Icon::OutputStyle,
        ItemType::Settings => Icon::Settings,
        ItemType::MemoryNote => Icon::MemoryNote,
    }
}

pub fn source_icon(source: &Source) -> Icon {
    match source {
        Source::Managed => Icon::Managed,
        Source::Synced => Icon::Synced,
        Source::User => Icon::User,
        Source::Project => Icon::Project,
        Source::ProjectLocal => Icon::ProjectLocal,
        Source::Memory => Icon::Memory,
        Source::Plugin { .. } => Icon::Plugin,
        Source::Connectors => Icon::Connectors,
    }
}

/// How a type's items load, for its sidebar row's tooltip.
pub fn type_note(item_type: ItemType) -> &'static str {
    match item_type {
        ItemType::ClaudeMd => "Load every session",
        ItemType::Rule => "Load every session, or when matching files are read",
        ItemType::Skill | ItemType::Agent | ItemType::Command => {
            "Descriptions load every session, the rest when used"
        }
        ItemType::Hook => "Run on events; some add their output to the context",
        ItemType::McpServer => "Tool lists load every session",
        ItemType::OutputStyle => "The chosen style loads every session",
        ItemType::Settings => "Not loaded into context",
        ItemType::MemoryNote => "The index loads every session, notes when used",
    }
}

/// What a hook on a context event adds (`scan::hook_adds_context`): its output, so its cost varies.
pub const ADDS_OUTPUT: &str = "Adds its output to the context";
/// The row figure of such a hook while it is active.
pub const VARIES: &str = "varies";

/// The Connectors' note while `claude mcp list` hasn't answered.
pub const CONNECTORS_PENDING: &str = "Checking MCP servers…";

/// What a source is, for its sidebar row's tooltip: its folder for User and Project.
pub fn source_note(source: &Source, environment: &Environment) -> String {
    match source {
        Source::User => environment.profile.display_path.clone(),
        Source::Project => environment
            .project
            .as_ref()
            .map(|project| project.display_path.clone())
            .unwrap_or_default(),
        Source::Managed => "Set by your organization · read-only".into(),
        Source::Synced => "From your Claude account · read-only".into(),
        Source::ProjectLocal => "Only you · not shared".into(),
        Source::Memory => "Notes Claude keeps for this project".into(),
        Source::Plugin { .. } => "Plugin · read-only".into(),
        Source::Connectors if environment.connectors_pending => CONNECTORS_PENDING.into(),
        Source::Connectors => "From claude mcp list".into(),
    }
}

/// What a source's group header adds to its title: none for User and Project, whose folders the title bar and Files
/// mode show.
pub fn section_note(source: &Source, environment: &Environment) -> Option<String> {
    if matches!(source, Source::User | Source::Project) {
        return None;
    }
    Some(source_note(source, environment))
}
