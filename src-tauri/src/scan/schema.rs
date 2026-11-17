//! The frontmatter schema that ships with the app (`schema.json`): the fields each item type knows, in display
//! order, with their kind. Never fetched (ADR 0016).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::item::ItemType;
use super::types::type_info;

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum FieldKind {
    String,
    /// Longer text, e.g. a description.
    Text,
    Boolean,
    Enum,
    /// A comma-separated list, e.g. tools.
    Csv,
    /// A YAML list.
    List,
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct FieldSpec {
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    pub description: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub options: Vec<String>,
    /// An enum that takes other values too, e.g. full model ids.
    #[serde(default)]
    pub allow_custom: bool,
    #[serde(default)]
    #[ts(type = "number | null")]
    pub max_length: Option<u32>,
    /// What Claude Code assumes when the field is missing.
    #[serde(default)]
    #[ts(type = "unknown")]
    pub default: Option<Value>,
    /// Its entries name Claude Code tools (`tools`, `allowed-tools`); validation flags unknown ones.
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    pub lists_tools: bool,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Schema {
    pub version: String,
    /// Claude Code's built-in tool names, for `tools` and `allowed-tools`.
    pub tools: Vec<String>,
    /// Words that tell Claude little about when to pick an item (`helper`, `various`).
    pub vague_phrases: Vec<String>,
    /// By type id (`types::TypeInfo::id`).
    types: BTreeMap<String, Vec<FieldSpec>>,
}

impl Schema {
    /// The fields `item_type` knows, in display order; none for types without frontmatter.
    pub fn fields(&self, item_type: ItemType) -> &[FieldSpec] {
        self.types
            .get(type_info(item_type).id)
            .map_or(&[], Vec::as_slice)
    }

    pub fn field(&self, item_type: ItemType, key: &str) -> Option<&FieldSpec> {
        self.fields(item_type).iter().find(|spec| spec.key == key)
    }
}

/// The bundled schema.
pub fn schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!("schema.json")).expect("the bundled schema is valid")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tool_catalog_holds_the_built_in_tools_by_their_exact_names() {
        let catalog = &schema().tools;

        for name in ["Read", "Write", "Edit", "Grep", "Glob", "Bash", "Task"] {
            assert!(catalog.iter().any(|tool| tool == name), "{name}");
        }
        for name in ["Grepp", "read", ""] {
            assert!(!catalog.iter().any(|tool| tool == name), "{name:?}");
        }
    }

    #[test]
    fn vague_phrases_are_lowercase_because_descriptions_are_compared_lowercased() {
        let phrases = &schema().vague_phrases;

        assert!(phrases.iter().any(|phrase| phrase == "helper"));
        assert!(phrases.iter().any(|phrase| phrase == "general purpose"));
        for phrase in phrases {
            assert!(!phrase.is_empty(), "{phrase:?}");
            assert_eq!(*phrase, phrase.to_lowercase(), "{phrase:?}");
        }
    }

    #[test]
    fn the_fields_that_list_tools_are_marked_and_the_others_are_not() {
        for (item_type, key, lists_tools) in [
            (ItemType::Skill, "allowed-tools", true),
            (ItemType::Agent, "tools", true),
            (ItemType::Agent, "disallowedTools", true),
            (ItemType::Command, "allowed-tools", true),
            (ItemType::Skill, "description", false),
            (ItemType::Agent, "model", false),
        ] {
            let spec = schema().field(item_type, key).unwrap();

            assert_eq!(spec.lists_tools, lists_tools, "{item_type:?} {key}");
        }
    }

    #[test]
    fn rules_have_no_field_that_lists_tools() {
        assert!(
            schema()
                .fields(ItemType::Rule)
                .iter()
                .all(|spec| !spec.lists_tools)
        );
    }

    #[test]
    fn a_field_spec_does_not_send_the_tool_marker_to_the_page() {
        let spec = schema().field(ItemType::Agent, "tools").unwrap();

        let json = serde_json::to_value(spec).unwrap();

        assert_eq!(json.get("listsTools"), None);
        assert_eq!(json["key"], "tools");
    }
}
