//! The type table: how each item type is named, in the order the app lists them.

use serde::Serialize;
use ts_rs::TS;

use super::item::ItemType;

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct TypeInfo {
    #[serde(rename = "type")]
    pub item_type: ItemType,
    /// Stable within item ids and on the command line: `skill`, `mcp-server`.
    pub id: &'static str,
    pub label: &'static str,
    /// The title of its sidebar row and list group: `Context Files`.
    pub plural: &'static str,
    /// The plural inside a sentence: `context files`, `MCP servers`.
    #[serde(skip)]
    #[ts(skip)]
    pub noun_plural: &'static str,
    /// Other names the command line accepts.
    pub aliases: &'static [&'static str],
}

/// Every item type, in display order: memory right after context files, since both are instructions that load
/// every session.
pub const TYPES: &[TypeInfo] = &[
    TypeInfo {
        item_type: ItemType::ClaudeMd,
        id: "claude-md",
        label: "Context file",
        plural: "Context Files",
        noun_plural: "context files",
        aliases: &["claude", "context"],
    },
    TypeInfo {
        item_type: ItemType::MemoryNote,
        id: "memory",
        label: "Memory note",
        plural: "Memory",
        noun_plural: "memory notes",
        aliases: &["memory-note", "note"],
    },
    TypeInfo {
        item_type: ItemType::Rule,
        id: "rule",
        label: "Rule",
        plural: "Rules",
        noun_plural: "rules",
        aliases: &[],
    },
    TypeInfo {
        item_type: ItemType::Skill,
        id: "skill",
        label: "Skill",
        plural: "Skills",
        noun_plural: "skills",
        aliases: &[],
    },
    TypeInfo {
        item_type: ItemType::Agent,
        id: "agent",
        label: "Agent",
        plural: "Agents",
        noun_plural: "agents",
        aliases: &["subagent"],
    },
    TypeInfo {
        item_type: ItemType::Command,
        id: "command",
        label: "Command",
        plural: "Commands",
        noun_plural: "commands",
        aliases: &["slash-command"],
    },
    TypeInfo {
        item_type: ItemType::Hook,
        id: "hook",
        label: "Hook",
        plural: "Hooks",
        noun_plural: "hooks",
        aliases: &[],
    },
    TypeInfo {
        item_type: ItemType::McpServer,
        id: "mcp-server",
        label: "MCP server",
        plural: "MCP Servers",
        noun_plural: "MCP servers",
        aliases: &["mcp", "server", "connector"],
    },
    TypeInfo {
        item_type: ItemType::OutputStyle,
        id: "output-style",
        label: "Output style",
        plural: "Output Styles",
        noun_plural: "output styles",
        aliases: &["style"],
    },
    TypeInfo {
        item_type: ItemType::Settings,
        id: "settings",
        label: "Settings file",
        plural: "Settings Files",
        noun_plural: "settings files",
        aliases: &["setting"],
    },
];

pub fn type_info(item_type: ItemType) -> &'static TypeInfo {
    TYPES
        .iter()
        .find(|info| info.item_type == item_type)
        .expect("every item type is in TYPES")
}

/// The type an id or alias names, ignoring case: `mcp` → MCP server.
pub fn type_named(name: &str) -> Option<&'static TypeInfo> {
    let name = name.to_ascii_lowercase();
    TYPES
        .iter()
        .find(|info| info.id == name || info.aliases.contains(&name.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERY_TYPE: [ItemType; 10] = [
        ItemType::ClaudeMd,
        ItemType::MemoryNote,
        ItemType::Rule,
        ItemType::Skill,
        ItemType::Agent,
        ItemType::Command,
        ItemType::Hook,
        ItemType::McpServer,
        ItemType::OutputStyle,
        ItemType::Settings,
    ];

    #[test]
    fn every_item_type_has_one_entry_in_display_order() {
        assert_eq!(
            TYPES.iter().map(|info| info.item_type).collect::<Vec<_>>(),
            EVERY_TYPE
        );
        for item_type in EVERY_TYPE {
            assert_eq!(type_info(item_type).item_type, item_type, "{item_type:?}");
        }
    }

    #[test]
    fn plurals_are_title_case_and_prose_plurals_are_lower_case() {
        let expected = [
            (
                ItemType::ClaudeMd,
                "Context file",
                "Context Files",
                "context files",
            ),
            (ItemType::Rule, "Rule", "Rules", "rules"),
            (ItemType::Skill, "Skill", "Skills", "skills"),
            (ItemType::Agent, "Agent", "Agents", "agents"),
            (ItemType::Command, "Command", "Commands", "commands"),
            (ItemType::Hook, "Hook", "Hooks", "hooks"),
            (
                ItemType::McpServer,
                "MCP server",
                "MCP Servers",
                "MCP servers",
            ),
            (
                ItemType::OutputStyle,
                "Output style",
                "Output Styles",
                "output styles",
            ),
            (
                ItemType::Settings,
                "Settings file",
                "Settings Files",
                "settings files",
            ),
            (
                ItemType::MemoryNote,
                "Memory note",
                "Memory",
                "memory notes",
            ),
        ];
        for (item_type, label, plural, noun_plural) in expected {
            let info = type_info(item_type);
            assert_eq!(
                (info.label, info.plural, info.noun_plural),
                (label, plural, noun_plural),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn the_type_table_serializes_label_and_plural_but_not_the_prose_plural() {
        let value = serde_json::to_value(type_info(ItemType::ClaudeMd)).unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "type": "claudeMd",
                "id": "claude-md",
                "label": "Context file",
                "plural": "Context Files",
                "aliases": ["claude", "context"],
            })
        );
    }

    #[test]
    fn a_name_is_an_id_or_alias_in_any_case() {
        for (name, expected) in [
            ("mcp", Some(ItemType::McpServer)),
            ("MCP", Some(ItemType::McpServer)),
            ("Mcp-Server", Some(ItemType::McpServer)),
            ("connector", Some(ItemType::McpServer)),
            ("SubAgent", Some(ItemType::Agent)),
            ("claude-md", Some(ItemType::ClaudeMd)),
            ("context", Some(ItemType::ClaudeMd)),
            ("note", Some(ItemType::MemoryNote)),
            ("slash-command", Some(ItemType::Command)),
            ("nope", None),
            ("", None),
        ] {
            assert_eq!(
                type_named(name).map(|info| info.item_type),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn ids_and_aliases_are_unique_and_each_names_its_own_type() {
        let mut names: Vec<&str> = Vec::new();
        for info in TYPES {
            for name in std::iter::once(&info.id).chain(info.aliases) {
                assert!(!names.contains(name), "{name} is used twice");
                let name: &str = name;
                names.push(name);
                assert_eq!(
                    type_named(name).map(|found| found.item_type),
                    Some(info.item_type),
                    "{name}"
                );
            }
        }
    }
}
