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
    /// A frontmatter field: the table shows its key as written, in the monospaced font, and the label in its
    /// tooltip.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub shows_key: bool,
    /// What Claude Code assumes because the field isn't set (`Inherits`, `All tools`); shown muted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub derived: bool,
    /// What the key does (a settings key), shown muted below the value.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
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
    /// A boolean field, shown as a switch.
    Flag {
        on: bool,
    },
    /// An agent's color: its name, and the palette's swatch for the colors Claude Code knows.
    Swatch {
        name: String,
        swatch: Option<String>,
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
            shows_key: false,
            derived: false,
            description: None,
        }
    }

    /// The row with what its key does.
    pub fn described(self, description: Option<&str>) -> Self {
        Self {
            description: description.map(String::from),
            ..self
        }
    }

    /// A frontmatter field's row, showing its key.
    pub fn field(key: &str, label: &str, value: PropertyValue) -> Self {
        Self {
            shows_key: true,
            ..Self::new(key, label, value)
        }
    }

    /// The value Claude Code assumes for a field that isn't set.
    pub fn derived(self) -> Self {
        Self {
            derived: true,
            ..self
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
            Self::Flag { .. } => false,
            Self::Swatch { name, .. } => name.trim().is_empty(),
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
                _ if item_type == ItemType::Agent && field.key == "color" => {
                    swatch(&compact(&field.value))
                }
                kind if kind == Some(FieldKind::Boolean) || field.value.is_boolean() => {
                    flag(&field.value)
                }
                _ => generic(&field.value),
            };
            (!value.is_empty()).then(|| Property::field(&field.key, &label, value))
        })
        .collect()
}

/// The agent colors Claude Code knows, each with a swatch in the palettes (`--swatch-<name>`).
const SWATCHES: &[&str] = &[
    "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink",
];

fn swatch(name: &str) -> PropertyValue {
    let known = name.trim().to_ascii_lowercase();
    PropertyValue::Swatch {
        name: name.trim().to_string(),
        swatch: SWATCHES.contains(&known.as_str()).then_some(known),
    }
}

/// `true`, `false` or their strings as a switch; anything else as it reads.
fn flag(value: &Value) -> PropertyValue {
    match value {
        Value::Bool(on) => PropertyValue::Flag { on: *on },
        Value::String(text) if text.trim().eq_ignore_ascii_case("true") => {
            PropertyValue::Flag { on: true }
        }
        Value::String(text) if text.trim().eq_ignore_ascii_case("false") => {
            PropertyValue::Flag { on: false }
        }
        other => generic(other),
    }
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
                Property::field(
                    "allowed-tools",
                    "Allowed tools",
                    list(&["Bash(git log:*)", "Read"], true)
                ),
                Property::field("model", "Model", PropertyValue::text("opus")),
                Property::field(
                    "disable-model-invocation",
                    "Only run manually",
                    PropertyValue::Flag { on: true }
                ),
                Property::field("custom-flag", "Custom flag", list(&["a", "b"], false)),
            ]
        );
    }

    #[test]
    fn boolean_fields_become_flags_whether_given_as_booleans_or_as_text() {
        for (value, expected) in [
            (json!(true), PropertyValue::Flag { on: true }),
            (json!(false), PropertyValue::Flag { on: false }),
            (json!("true"), PropertyValue::Flag { on: true }),
            (json!(" False "), PropertyValue::Flag { on: false }),
            (json!("TRUE"), PropertyValue::Flag { on: true }),
            (json!("sometimes"), PropertyValue::text("sometimes")),
        ] {
            assert_eq!(
                field_rows(
                    ItemType::Skill,
                    &[field("disable-model-invocation", value.clone())]
                ),
                [Property::field(
                    "disable-model-invocation",
                    "Only run manually",
                    expected
                )],
                "{value}"
            );
        }
    }

    #[test]
    fn a_boolean_in_a_field_the_schema_does_not_know_is_a_flag_too() {
        assert_eq!(
            field_rows(ItemType::Rule, &[field("experimental", json!(false))]),
            [Property::field(
                "experimental",
                "Experimental",
                PropertyValue::Flag { on: false }
            )]
        );
    }

    #[test]
    fn an_agents_color_is_a_swatch_for_the_colors_claude_code_knows() {
        for (value, expected) in [
            ("blue", Some("blue")),
            ("Purple", Some("purple")),
            (" red ", Some("red")),
            ("teal", None),
        ] {
            assert_eq!(
                field_rows(ItemType::Agent, &[field("color", json!(value))]),
                [Property::field(
                    "color",
                    "Color",
                    PropertyValue::Swatch {
                        name: value.trim().into(),
                        swatch: expected.map(String::from),
                    }
                )],
                "{value}"
            );
        }
    }

    #[test]
    fn an_empty_color_leaves_no_row_and_a_color_on_other_types_is_plain_text() {
        assert_eq!(
            field_rows(ItemType::Agent, &[field("color", json!(" "))]),
            Vec::<Property>::new()
        );
        assert_eq!(
            field_rows(ItemType::Rule, &[field("color", json!("blue"))]),
            [Property::field(
                "color",
                "Color",
                PropertyValue::text("blue")
            )]
        );
    }

    #[test]
    fn a_flag_is_never_empty_and_a_swatch_is_when_it_has_no_name() {
        assert!(!PropertyValue::Flag { on: false }.is_empty());
        assert!(
            PropertyValue::Swatch {
                name: " ".into(),
                swatch: None
            }
            .is_empty()
        );
        assert!(
            !PropertyValue::Swatch {
                name: "teal".into(),
                swatch: None
            }
            .is_empty()
        );
    }

    #[test]
    fn a_field_row_shows_its_key_and_a_derived_one_is_muted() {
        let plain = Property::new("a", "A", PropertyValue::text("x"));
        let field = Property::field("a", "A", PropertyValue::text("x"));

        assert_eq!((plain.shows_key, plain.derived), (false, false));
        assert_eq!((field.shows_key, field.derived), (true, false));
        assert_eq!(
            (field.clone().derived().shows_key, field.derived().derived),
            (true, true)
        );
    }

    #[test]
    fn shows_key_and_derived_are_sent_only_when_set_and_flags_and_swatches_carry_their_tags() {
        let rows = vec![
            Property::field("b", "B", PropertyValue::Flag { on: true }).derived(),
            Property::field(
                "c",
                "C",
                PropertyValue::Swatch {
                    name: "blue".into(),
                    swatch: Some("blue".into()),
                },
            ),
            Property::new(
                "d",
                "D",
                PropertyValue::Swatch {
                    name: "teal".into(),
                    swatch: None,
                },
            ),
        ];

        assert_eq!(
            serde_json::to_value(&rows).unwrap(),
            json!([
                { "key": "b", "label": "B", "value": { "kind": "flag", "on": true },
                  "showsKey": true, "derived": true },
                { "key": "c", "label": "C",
                  "value": { "kind": "swatch", "name": "blue", "swatch": "blue" },
                  "showsKey": true },
                { "key": "d", "label": "D",
                  "value": { "kind": "swatch", "name": "teal", "swatch": null } },
            ])
        );
    }

    #[test]
    fn a_csv_field_given_as_a_yaml_list_shows_its_items_and_a_rule_shows_its_globs() {
        let tools = [field("tools", json!(["Read", "Grep"]))];
        let paths = [field("paths", json!(["**/*.ts", "**/*.tsx"]))];

        assert_eq!(
            field_rows(ItemType::Agent, &tools),
            [Property::field(
                "tools",
                "Tools",
                list(&["Read", "Grep"], true)
            )]
        );
        assert_eq!(
            field_rows(ItemType::Rule, &paths),
            [Property::field(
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
