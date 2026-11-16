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
}

#[derive(Deserialize, Debug)]
pub struct Schema {
    pub version: String,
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
