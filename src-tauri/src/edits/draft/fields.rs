//! Frontmatter values as the editor holds them and back: one line or more of text, an on/off/unset flag, a list.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::scan::frontmatter::{is_one_entry, split_list};
use crate::scan::schema::{FieldKind, FieldSpec};

/// A field's value in the editor; an empty one leaves the field out of the file.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum DraftValue {
    /// String, text and enum fields.
    Text { text: String },
    /// Boolean fields; `None` leaves Claude Code's default.
    Flag { on: Option<bool> },
    /// Comma-separated and YAML list fields.
    List { items: Vec<String> },
}

impl DraftValue {
    /// The editor's value of a field of `spec` as written in the file (`None`: missing).
    pub fn of(spec: &FieldSpec, value: Option<&Value>) -> Self {
        match spec.kind {
            FieldKind::Boolean => Self::Flag {
                on: match value {
                    Some(Value::Bool(on)) => Some(*on),
                    Some(Value::String(text)) if text.trim().eq_ignore_ascii_case("true") => {
                        Some(true)
                    }
                    Some(Value::String(text)) if text.trim().eq_ignore_ascii_case("false") => {
                        Some(false)
                    }
                    _ => None,
                },
            },
            FieldKind::Csv | FieldKind::List => Self::List {
                items: list_items(value),
            },
            FieldKind::String | FieldKind::Text | FieldKind::Enum => Self::Text {
                text: match value {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(text)) => text.clone(),
                    Some(other) => other.to_string(),
                },
            },
        }
    }

    /// The same value as the editor compares it: text without surrounding whitespace, list entries trimmed and
    /// empty ones dropped.
    pub fn normalized(&self) -> Self {
        match self {
            Self::Text { text } => Self::Text {
                text: text.trim().to_string(),
            },
            Self::Flag { on } => Self::Flag { on: *on },
            Self::List { items } => Self::List {
                items: items
                    .iter()
                    .map(|item| item.trim().to_string())
                    .filter(|item| !item.is_empty())
                    .collect(),
            },
        }
    }

    pub fn is_empty(&self) -> bool {
        match self.normalized() {
            Self::Text { text } => text.is_empty(),
            Self::Flag { on } => on.is_none(),
            Self::List { items } => items.is_empty(),
        }
    }

    /// The value to write; `previous` (the value in the file) decides between a comma-separated string and a
    /// YAML list, keeping the file's style, unless an entry would split as text (`is_one_entry`). `None` for an empty value.
    pub fn to_yaml(&self, spec: &FieldSpec, previous: Option<&Value>) -> Option<Value> {
        if self.is_empty() {
            return None;
        }
        Some(match self.normalized() {
            Self::Text { text } => Value::String(text),
            Self::Flag { on } => Value::Bool(on.unwrap_or_default()),
            Self::List { items } => {
                let as_list = items.iter().any(|item| !is_one_entry(item))
                    || match previous {
                        Some(Value::Array(_)) => true,
                        Some(Value::String(_)) => false,
                        _ => spec.kind == FieldKind::List,
                    };
                if as_list {
                    Value::Array(items.into_iter().map(Value::String).collect())
                } else {
                    Value::String(items.join(", "))
                }
            }
        })
    }
}

fn list_items(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .collect(),
        Some(Value::String(text)) => split_list(text),
        None | Some(Value::Null) => Vec::new(),
        Some(other) => vec![other.to_string()],
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::ItemType;
    use crate::scan::schema::schema;

    fn spec(item_type: ItemType, key: &str) -> &'static FieldSpec {
        schema()
            .field(item_type, key)
            .unwrap_or_else(|| panic!("no field {key}"))
    }

    fn text(value: &str) -> DraftValue {
        DraftValue::Text { text: value.into() }
    }

    fn items(values: &[&str]) -> DraftValue {
        DraftValue::List {
            items: values.iter().map(|v| v.to_string()).collect(),
        }
    }

    #[test]
    fn a_flag_reads_booleans_and_the_text_true_or_false() {
        let flag = spec(ItemType::Skill, "disable-model-invocation");

        for (value, expected) in [
            (Some(json!(true)), Some(true)),
            (Some(json!(false)), Some(false)),
            (Some(json!("TRUE")), Some(true)),
            (Some(json!(" false ")), Some(false)),
            (Some(json!("yes")), None),
            (Some(json!(1)), None),
            (Some(json!(null)), None),
            (None, None),
        ] {
            assert_eq!(
                DraftValue::of(flag, value.as_ref()),
                DraftValue::Flag { on: expected },
                "{value:?}"
            );
        }
    }

    #[test]
    fn a_list_reads_a_yaml_list_or_comma_separated_text() {
        let tools = spec(ItemType::Agent, "tools");

        for (value, expected) in [
            (Some(json!(["Read", "Grep"])), vec!["Read", "Grep"]),
            (
                Some(json!("Read, Grep,, Edit")),
                vec!["Read", "Grep", "Edit"],
            ),
            (Some(json!([1, "x"])), vec!["1", "x"]),
            (Some(json!(5)), vec!["5"]),
            (Some(json!(null)), vec![]),
            (None, vec![]),
        ] {
            assert_eq!(
                DraftValue::of(tools, value.as_ref()),
                items(&expected),
                "{value:?}"
            );
        }
    }

    #[test]
    fn text_keeps_the_written_value_and_shows_other_scalars_as_text() {
        let description = spec(ItemType::Skill, "description");

        for (value, expected) in [
            (Some(json!("Padded  ")), "Padded  "),
            (Some(json!(3)), "3"),
            (Some(json!(true)), "true"),
            (Some(json!(null)), ""),
            (None, ""),
        ] {
            assert_eq!(
                DraftValue::of(description, value.as_ref()),
                text(expected),
                "{value:?}"
            );
        }
    }

    #[test]
    fn normalizing_trims_text_and_list_entries_and_drops_empty_entries() {
        assert_eq!(text("  hi \n").normalized(), text("hi"));
        assert_eq!(
            items(&[" a ", "", "  ", "b"]).normalized(),
            items(&["a", "b"])
        );
        assert_eq!(
            DraftValue::Flag { on: Some(false) }.normalized(),
            DraftValue::Flag { on: Some(false) }
        );
    }

    #[test]
    fn a_value_is_empty_when_nothing_is_left_after_normalizing() {
        for (value, empty) in [
            (text(""), true),
            (text(" \n "), true),
            (text("a"), false),
            (items(&[]), true),
            (items(&["", " "]), true),
            (items(&["a"]), false),
            (DraftValue::Flag { on: None }, true),
            (DraftValue::Flag { on: Some(false) }, false),
        ] {
            assert_eq!(value.is_empty(), empty, "{value:?}");
        }
    }

    #[test]
    fn an_empty_value_is_written_as_no_field() {
        let tools = spec(ItemType::Agent, "tools");

        for value in [text("  "), items(&[" "]), DraftValue::Flag { on: None }] {
            assert_eq!(
                value.to_yaml(tools, Some(&json!("Read"))),
                None,
                "{value:?}"
            );
        }
    }

    #[test]
    fn text_and_flags_are_written_as_strings_and_booleans() {
        let model = spec(ItemType::Agent, "model");
        let flag = spec(ItemType::Skill, "disable-model-invocation");

        assert_eq!(text("  opus ").to_yaml(model, None), Some(json!("opus")));
        assert_eq!(
            DraftValue::Flag { on: Some(false) }.to_yaml(flag, None),
            Some(json!(false))
        );
        assert_eq!(
            DraftValue::Flag { on: Some(true) }.to_yaml(flag, Some(&json!("True"))),
            Some(json!(true))
        );
    }

    #[test]
    fn a_list_keeps_the_style_the_file_already_uses() {
        let tools = spec(ItemType::Agent, "tools");
        let paths = spec(ItemType::Rule, "paths");
        let entries = items(&[" Read ", "", "Grep"]);

        for (spec, previous, expected) in [
            (tools, Some(json!(["x"])), json!(["Read", "Grep"])),
            (tools, Some(json!("x, y")), json!("Read, Grep")),
            (tools, None, json!("Read, Grep")),
            (paths, Some(json!("x, y")), json!("Read, Grep")),
            (paths, None, json!(["Read", "Grep"])),
        ] {
            assert_eq!(
                entries.to_yaml(spec, previous.as_ref()),
                Some(expected),
                "{} after {previous:?}",
                spec.key
            );
        }
    }

    #[test]
    fn an_entry_with_a_comma_makes_the_value_a_list_whatever_the_file_used() {
        let tools = spec(ItemType::Agent, "tools");
        let paths = spec(ItemType::Rule, "paths");
        let entries = items(&["src/**", "src/a, src/b"]);

        for (spec, previous) in [
            (paths, Some(json!("src/**"))),
            (tools, Some(json!("a, b"))),
            (tools, None),
        ] {
            assert_eq!(
                entries.to_yaml(spec, previous.as_ref()),
                Some(json!(["src/**", "src/a, src/b"])),
                "{} after {previous:?}",
                spec.key
            );
        }
    }

    #[test]
    fn a_string_list_with_a_brace_glob_opens_as_one_item_and_survives_adding_another() {
        let paths = spec(ItemType::Rule, "paths");
        let previous = json!("src/**/*.{ts,tsx}");

        let opened = DraftValue::of(paths, Some(&previous));
        assert_eq!(opened, items(&["src/**/*.{ts,tsx}"]));

        let edited = items(&["src/**/*.{ts,tsx}", "docs/**"]);
        let written = edited.to_yaml(paths, Some(&previous)).unwrap();
        assert_eq!(written, json!("src/**/*.{ts,tsx}, docs/**"));
        assert_eq!(
            split_list(written.as_str().unwrap()),
            ["src/**/*.{ts,tsx}", "docs/**"]
        );
    }

    #[test]
    fn a_brace_glob_alone_is_no_reason_for_a_yaml_list() {
        let paths = spec(ItemType::Rule, "paths");

        assert_eq!(
            items(&["src/**/*.{ts,tsx}"]).to_yaml(paths, Some(&json!("x"))),
            Some(json!("src/**/*.{ts,tsx}"))
        );
    }

    #[test]
    fn values_have_the_shapes_the_page_expects() {
        for (value, expected) in [
            (text("a"), json!({ "kind": "text", "text": "a" })),
            (
                DraftValue::Flag { on: None },
                json!({ "kind": "flag", "on": null }),
            ),
            (
                DraftValue::Flag { on: Some(true) },
                json!({ "kind": "flag", "on": true }),
            ),
            (
                items(&["a", "b"]),
                json!({ "kind": "list", "items": ["a", "b"] }),
            ),
        ] {
            assert_eq!(serde_json::to_value(&value).unwrap(), expected, "{value:?}");
            assert_eq!(
                serde_json::from_value::<DraftValue>(expected).unwrap(),
                value
            );
        }
    }
}
