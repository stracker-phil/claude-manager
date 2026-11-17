//! Labelled values the detail shows in tables: an item's frontmatter fields, and the readable rows of settings
//! files, MCP servers and hooks. Values of secret-looking names are masked.

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::scan::names::humanize;
use crate::scan::schema::{FieldKind, schema};
use crate::scan::{Field, ItemType};

/// What a masked value shows instead.
pub const MASK: &str = "••••••";
/// Parts of environment variable and header names whose values stay hidden.
const SECRET_PARTS: &[&str] = &[
    "key",
    "token",
    "secret",
    "password",
    "passwd",
    "credential",
    "auth",
    "cookie",
    "session",
];

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub key: String,
    pub label: String,
    pub value: PropertyValue,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PropertyValue {
    Text {
        text: String,
    },
    /// Machine text (a command, a URL), in the monospaced font.
    Code {
        text: String,
    },
    /// `code` lists show their items in the monospaced font (tools, permission rules).
    List {
        items: Vec<String>,
        code: bool,
    },
    Pairs {
        pairs: Vec<Pair>,
    },
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub key: String,
    pub value: String,
    /// The value is a secret and shows as `MASK`.
    pub masked: bool,
}

/// Rows under a heading: a settings file's Permissions, an MCP server's Server.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PropertyGroup {
    pub title: String,
    pub rows: Vec<Property>,
}

impl Property {
    pub fn new(key: &str, label: &str, value: PropertyValue) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            value,
        }
    }
}

impl PropertyValue {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text { text: text.into() }
    }

    pub fn code(text: impl Into<String>) -> Self {
        Self::Code { text: text.into() }
    }

    pub fn code_list(items: Vec<String>) -> Self {
        Self::List { items, code: true }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Text { text } | Self::Code { text } => text.trim().is_empty(),
            Self::List { items, .. } => items.is_empty(),
            Self::Pairs { pairs } => pairs.is_empty(),
        }
    }
}

/// The frontmatter fields as table rows, in schema order; the name and description (the title and lead) and
/// empty values left out.
pub fn field_rows(item_type: ItemType, fields: &[Field]) -> Vec<Property> {
    fields
        .iter()
        .filter(|field| !matches!(field.key.as_str(), "name" | "description"))
        .filter_map(|field| {
            let spec = schema().field(item_type, &field.key);
            let label = spec.map_or_else(|| humanize(&field.key), |spec| spec.label.clone());
            let value = match spec.map(|spec| spec.kind) {
                Some(FieldKind::Csv | FieldKind::List) => {
                    PropertyValue::code_list(list_items(&field.value))
                }
                _ => generic(&field.value),
            };
            (!value.is_empty()).then(|| Property::new(&field.key, &label, value))
        })
        .collect()
}

/// A YAML list or a comma-separated string as items.
fn list_items(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items.iter().map(compact).collect(),
        Value::String(text) => text
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(String::from)
            .collect(),
        Value::Null => Vec::new(),
        other => vec![compact(other)],
    }
}

/// Any JSON value as a row: On/Off, a list, pairs, or text.
pub fn generic(value: &Value) -> PropertyValue {
    match value {
        Value::Bool(on) => PropertyValue::text(if *on { "On" } else { "Off" }),
        Value::Array(items) => PropertyValue::List {
            items: items.iter().map(compact).collect(),
            code: false,
        },
        Value::Object(map) => PropertyValue::Pairs {
            pairs: map
                .iter()
                .map(|(key, value)| Pair {
                    key: key.clone(),
                    value: compact(value),
                    masked: false,
                })
                .collect(),
        },
        Value::Null => PropertyValue::text(""),
        other => PropertyValue::text(compact(other)),
    }
}

/// Name/value pairs with the values of secret-looking names masked (environment variables, headers).
pub fn masked_pairs(value: &Value) -> PropertyValue {
    let pairs = value
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| {
            let masked = is_secret_name(key);
            Pair {
                key: key.clone(),
                value: if masked { MASK.into() } else { compact(value) },
                masked,
            }
        })
        .collect();
    PropertyValue::Pairs { pairs }
}

pub fn is_secret_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    SECRET_PARTS.iter().any(|part| name.contains(part))
}

/// A string as is; anything else as compact JSON.
pub fn compact(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `alwaysThinkingEnabled` → "Always thinking enabled".
pub fn label_for(key: &str) -> String {
    let mut words = String::new();
    for (index, c) in key.chars().enumerate() {
        if c.is_uppercase() && index > 0 {
            words.push('-');
        }
        words.extend(c.to_lowercase());
    }
    humanize(&words)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn field(key: &str, value: Value) -> Field {
        Field {
            key: key.into(),
            value,
        }
    }

    fn pair(key: &str, value: &str, masked: bool) -> Pair {
        Pair {
            key: key.into(),
            value: value.into(),
            masked,
        }
    }

    fn list(items: &[&str], code: bool) -> PropertyValue {
        PropertyValue::List {
            items: items.iter().map(|item| item.to_string()).collect(),
            code,
        }
    }

    #[test]
    fn names_with_a_secret_part_are_secret_in_any_case() {
        for name in [
            "EXAMPLE_API_KEY",
            "github_token",
            "Client_Secret",
            "DB_PASSWORD",
            "db_passwd",
            "AWS_CREDENTIALS",
            "Authorization",
            "Set-Cookie",
            "SESSION_ID",
        ] {
            assert!(is_secret_name(name), "{name}");
        }
    }

    #[test]
    fn other_names_are_not_secret() {
        for name in ["EXAMPLE_LOG_LEVEL", "PATH", "Content-Type", "Accept", ""] {
            assert!(!is_secret_name(name), "{name:?}");
        }
    }

    #[test]
    fn masked_pairs_hide_only_the_values_of_secret_names() {
        let env = json!({
            "EXAMPLE_API_KEY": "abc123",
            "EXAMPLE_LOG_LEVEL": "info",
            "EXAMPLE_RETRIES": 3,
            "Authorization": "Bearer abc123",
        });

        assert_eq!(
            masked_pairs(&env),
            PropertyValue::Pairs {
                pairs: vec![
                    pair("EXAMPLE_API_KEY", MASK, true),
                    pair("EXAMPLE_LOG_LEVEL", "info", false),
                    pair("EXAMPLE_RETRIES", "3", false),
                    pair("Authorization", MASK, true),
                ]
            }
        );
        assert_eq!(MASK, "••••••");
    }

    #[test]
    fn masked_pairs_of_something_that_is_no_object_are_empty() {
        for value in [json!(null), json!("KEY=1"), json!(["a"])] {
            assert_eq!(
                masked_pairs(&value),
                PropertyValue::Pairs { pairs: vec![] },
                "{value}"
            );
        }
    }

    #[test]
    fn any_json_value_becomes_the_row_that_suits_it() {
        assert_eq!(generic(&json!(true)), PropertyValue::text("On"));
        assert_eq!(generic(&json!(false)), PropertyValue::text("Off"));
        assert_eq!(generic(&json!(30)), PropertyValue::text("30"));
        assert_eq!(generic(&json!("opus")), PropertyValue::text("opus"));
        assert_eq!(generic(&json!(null)), PropertyValue::text(""));
        assert_eq!(generic(&json!(["a", 1])), list(&["a", "1"], false));
        assert_eq!(
            generic(&json!({ "EXAMPLE_API_KEY": "abc", "depth": { "x": 1 } })),
            PropertyValue::Pairs {
                pairs: vec![
                    pair("EXAMPLE_API_KEY", "abc", false),
                    pair("depth", "{\"x\":1}", false),
                ]
            }
        );
    }

    #[test]
    fn a_code_list_shows_its_items_in_the_monospaced_font() {
        assert_eq!(
            PropertyValue::code_list(vec!["a".into(), "b".into()]),
            list(&["a", "b"], true)
        );
    }

    #[test]
    fn a_value_is_empty_when_it_has_nothing_to_show() {
        for value in [
            PropertyValue::text(""),
            PropertyValue::text("  \n"),
            PropertyValue::code(" "),
            list(&[], true),
            PropertyValue::Pairs { pairs: vec![] },
        ] {
            assert!(value.is_empty(), "{value:?}");
        }
        for value in [
            PropertyValue::text("x"),
            PropertyValue::code("x"),
            list(&[""], false),
            PropertyValue::Pairs {
                pairs: vec![pair("a", "", false)],
            },
        ] {
            assert!(!value.is_empty(), "{value:?}");
        }
    }

    #[test]
    fn frontmatter_rows_follow_the_fields_leave_out_name_description_and_empty_values() {
        let fields = [
            field("name", json!("release-notes")),
            field("description", json!("Drafts notes.")),
            field("allowed-tools", json!("Bash(git log:*), Read")),
            field("model", json!("opus")),
            field("argument-hint", json!("")),
            field("disable-model-invocation", json!(true)),
            field("custom-flag", json!(["a", "b"])),
        ];

        assert_eq!(
            field_rows(ItemType::Skill, &fields),
            [
                Property::new(
                    "allowed-tools",
                    "Allowed tools",
                    list(&["Bash(git log:*)", "Read"], true)
                ),
                Property::new("model", "Model", PropertyValue::text("opus")),
                Property::new(
                    "disable-model-invocation",
                    "Only run manually",
                    PropertyValue::text("On")
                ),
                Property::new("custom-flag", "Custom flag", list(&["a", "b"], false)),
            ]
        );
    }

    #[test]
    fn a_csv_field_given_as_a_yaml_list_shows_its_items_and_a_rule_shows_its_globs() {
        let tools = [field("tools", json!(["Read", "Grep"]))];
        let paths = [field("paths", json!(["**/*.ts", "**/*.tsx"]))];

        assert_eq!(
            field_rows(ItemType::Agent, &tools),
            [Property::new(
                "tools",
                "Tools",
                list(&["Read", "Grep"], true)
            )]
        );
        assert_eq!(
            field_rows(ItemType::Rule, &paths),
            [Property::new(
                "paths",
                "Applies to",
                list(&["**/*.ts", "**/*.tsx"], true)
            )]
        );
    }

    #[test]
    fn a_label_is_made_of_the_words_of_a_camel_case_key() {
        for (key, expected) in [
            ("alwaysThinkingEnabled", "Always thinking enabled"),
            ("theme", "Theme"),
            ("cleanupPeriodDays", "Cleanup period days"),
        ] {
            assert_eq!(label_for(key), expected, "{key}");
        }
    }

    #[test]
    fn property_values_serialize_with_a_kind_tag_and_camel_case_fields() {
        let rows = vec![
            Property::new("a", "A", PropertyValue::text("x")),
            Property::new("b", "B", PropertyValue::code("y")),
            Property::new("c", "C", list(&["z"], true)),
            Property::new(
                "d",
                "D",
                PropertyValue::Pairs {
                    pairs: vec![pair("K", MASK, true)],
                },
            ),
        ];

        assert_eq!(
            serde_json::to_value(&rows).unwrap(),
            json!([
                { "key": "a", "label": "A", "value": { "kind": "text", "text": "x" } },
                { "key": "b", "label": "B", "value": { "kind": "code", "text": "y" } },
                { "key": "c", "label": "C", "value": { "kind": "list", "items": ["z"], "code": true } },
                { "key": "d", "label": "D", "value": {
                    "kind": "pairs",
                    "pairs": [{ "key": "K", "value": "••••••", "masked": true }]
                } },
            ])
        );
    }
}
