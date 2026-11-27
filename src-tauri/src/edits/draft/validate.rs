//! What a draft must satisfy before it can be planned: required fields, lengths, single lines, enum values, list
//! entries, a skill's or agent's name, valid JSON for JSON files. The rules apply to fields the draft changed, so
//! a value the file already had (an empty required field among them) never blocks saving another change.

use serde::Serialize;
use ts_rs::TS;

use super::fields::DraftValue;
use super::{BODY_FIELD, TEXT_FIELD};
use crate::scan::ItemType;
use crate::scan::frontmatter::is_one_entry;
use crate::scan::schema::{FieldKind, FieldSpec};

/// The types whose `name` Claude Code takes as a slug.
const NAME_PATTERN_TYPES: [ItemType; 2] = [ItemType::Skill, ItemType::Agent];

/// What is wrong with one field of a draft; `field` is the field's key, `body` or `text`.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: &str, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// The error of a field of `spec` whose value is `value`, if any; `changed` says whether the draft changed it.
pub fn field_errors(
    item_type: ItemType,
    spec: &FieldSpec,
    value: &DraftValue,
    changed: bool,
) -> Option<FieldError> {
    let error = |message: String| Some(FieldError::new(&spec.key, message));
    if !changed {
        return None;
    }
    if value.is_empty() {
        return spec
            .required
            .then(|| FieldError::new(&spec.key, format!("{} is required", spec.label)));
    }
    match value.normalized() {
        DraftValue::Text { text } => text_error(item_type, spec, &text).and_then(error),
        DraftValue::List { items } => list_error(spec, &items).and_then(error),
        DraftValue::Flag { .. } => None,
    }
}

fn text_error(item_type: ItemType, spec: &FieldSpec, text: &str) -> Option<String> {
    if let Some(max) = spec.max_length
        && text.chars().count() > max as usize
    {
        return Some(format!("At most {max} characters"));
    }
    if matches!(spec.kind, FieldKind::String | FieldKind::Enum) && text.contains('\n') {
        return Some("One line only".into());
    }
    if spec.kind == FieldKind::Enum && !spec.allow_custom && !spec.options.iter().any(|o| o == text)
    {
        return Some(format!("One of {}", spec.options.join(", ")));
    }
    if spec.key == "name" && NAME_PATTERN_TYPES.contains(&item_type) && !is_slug(text) {
        return Some("Lowercase letters, digits and hyphens only".into());
    }
    None
}

fn list_error(spec: &FieldSpec, items: &[String]) -> Option<String> {
    if spec.kind == FieldKind::Csv && items.iter().any(|item| !is_one_entry(item)) {
        return Some("An entry can't contain a comma outside braces and parentheses".into());
    }
    if items.iter().any(|item| item.contains('\n')) {
        return Some("An entry is one line".into());
    }
    None
}

/// `release-notes`: lowercase letters and digits in words joined by single hyphens.
pub fn is_slug(text: &str) -> bool {
    !text.is_empty()
        && text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// A body that would read as a frontmatter block when the file has none.
pub fn body_error(has_fields: bool, body: &str) -> Option<FieldError> {
    let opens_with_fence = body
        .trim_start_matches(['\n', '\r'])
        .lines()
        .next()
        .map(str::trim_end)
        == Some("---");
    (!has_fields && opens_with_fence)
        .then(|| FieldError::new(BODY_FIELD, "The body can't start with a `---` line"))
}

/// A JSON file's text must stay JSON.
pub fn json_error(text: &str) -> Option<FieldError> {
    serde_json::from_str::<serde_json::Value>(text)
        .err()
        .map(|e| FieldError::new(TEXT_FIELD, format!("Not valid JSON: {e}")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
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

    fn error(field: &str, message: &str) -> Option<FieldError> {
        Some(FieldError::new(field, message))
    }

    fn check(item_type: ItemType, key: &str, value: &DraftValue) -> Option<FieldError> {
        field_errors(item_type, spec(item_type, key), value, true)
    }

    #[test]
    fn emptying_a_required_field_is_an_error_but_an_empty_one_left_alone_is_not() {
        for (item_type, key, message) in [
            (ItemType::Skill, "name", "Name is required"),
            (ItemType::Skill, "description", "Description is required"),
            (ItemType::Agent, "description", "Description is required"),
        ] {
            for value in [text(""), text("  \n ")] {
                assert_eq!(
                    field_errors(item_type, spec(item_type, key), &value, true),
                    error(key, message),
                    "{key} {value:?} changed"
                );
                assert_eq!(
                    field_errors(item_type, spec(item_type, key), &value, false),
                    None,
                    "{key} {value:?} unchanged"
                );
            }
        }
    }

    #[test]
    fn an_empty_optional_field_is_fine() {
        assert_eq!(check(ItemType::Skill, "argument-hint", &text("")), None);
        assert_eq!(check(ItemType::Agent, "tools", &items(&[])), None);
        assert_eq!(
            check(
                ItemType::Skill,
                "user-invocable",
                &DraftValue::Flag { on: None }
            ),
            None
        );
    }

    #[test]
    fn the_length_limit_counts_characters_and_applies_to_changed_values() {
        let description = spec(ItemType::Skill, "description");

        assert_eq!(
            field_errors(ItemType::Skill, description, &text(&"é".repeat(1024)), true),
            None
        );
        assert_eq!(
            field_errors(ItemType::Skill, description, &text(&"é".repeat(1025)), true),
            error("description", "At most 1024 characters")
        );
        assert_eq!(
            field_errors(
                ItemType::Skill,
                description,
                &text(&"a".repeat(1025)),
                false
            ),
            None
        );
        assert_eq!(
            check(ItemType::Skill, "name", &text(&"a".repeat(65))),
            error("name", "At most 64 characters")
        );
    }

    #[test]
    fn single_line_fields_refuse_line_breaks_and_text_fields_take_them() {
        assert_eq!(
            check(ItemType::Skill, "argument-hint", &text("a\nb")),
            error("argument-hint", "One line only")
        );
        assert_eq!(
            check(ItemType::Skill, "model", &text("a\nb")),
            error("model", "One line only")
        );
        assert_eq!(check(ItemType::Skill, "description", &text("a\nb")), None);
    }

    #[test]
    fn a_fixed_enum_takes_only_its_options_and_a_custom_one_takes_any_value() {
        assert_eq!(
            check(ItemType::Agent, "color", &text("magenta")),
            error(
                "color",
                "One of red, orange, yellow, green, cyan, blue, purple, pink"
            )
        );
        assert_eq!(check(ItemType::Agent, "color", &text(" blue ")), None);
        assert_eq!(
            check(ItemType::Skill, "model", &text("claude-custom")),
            None
        );
        assert_eq!(check(ItemType::Skill, "model", &text("haiku")), None);
    }

    #[test]
    fn a_skill_or_agent_name_is_a_lowercase_slug_when_it_changed() {
        for item_type in [ItemType::Skill, ItemType::Agent] {
            for name in [
                "Release Notes",
                "release_notes",
                "-a",
                "a-",
                "a--b",
                "Ünï",
                "release notes",
            ] {
                assert_eq!(
                    check(item_type, "name", &text(name)),
                    error("name", "Lowercase letters, digits and hyphens only"),
                    "{item_type:?} {name}"
                );
            }
            for name in ["release-notes", "a1", "v2-beta", "x"] {
                assert_eq!(check(item_type, "name", &text(name)), None, "{name}");
            }
        }
    }

    #[test]
    fn a_name_that_did_not_change_is_never_blocked_and_other_types_take_any_name() {
        let name = spec(ItemType::Skill, "name");

        assert_eq!(
            field_errors(ItemType::Skill, name, &text("Legacy Name"), false),
            None
        );
        assert_eq!(
            check(ItemType::OutputStyle, "name", &text("Fancy Name")),
            None
        );
        assert_eq!(check(ItemType::MemoryNote, "name", &text("A note")), None);
    }

    #[test]
    fn a_comma_separated_entry_cannot_hold_a_comma_but_a_yaml_list_entry_can() {
        assert_eq!(
            check(ItemType::Agent, "tools", &items(&["Read, Grep"])),
            error(
                "tools",
                "An entry can't contain a comma outside braces and parentheses"
            )
        );
        assert_eq!(
            check(ItemType::Agent, "tools", &items(&["Read", "Grep"])),
            None
        );
        assert_eq!(check(ItemType::Rule, "paths", &items(&["a, b"])), None);
    }

    #[test]
    fn a_comma_separated_entry_may_hold_commas_inside_braces_and_parentheses() {
        for entry in ["Bash(git add, git commit)", "src/{a,b}/**"] {
            assert_eq!(
                check(ItemType::Agent, "tools", &items(&[entry])),
                None,
                "{entry}"
            );
        }
    }

    #[test]
    fn a_list_entry_is_one_line() {
        assert_eq!(
            check(ItemType::Rule, "paths", &items(&["a\nb"])),
            error("paths", "An entry is one line")
        );
        assert_eq!(
            check(ItemType::Agent, "tools", &items(&["a\nb"])),
            error("tools", "An entry is one line")
        );
    }

    #[test]
    fn a_list_that_did_not_change_is_never_blocked() {
        let tools = spec(ItemType::Agent, "tools");

        assert_eq!(
            field_errors(ItemType::Agent, tools, &items(&["a, b"]), false),
            None
        );
    }

    #[test]
    fn a_body_that_would_read_as_frontmatter_is_refused_only_without_fields() {
        let refused = error("body", "The body can't start with a `---` line");

        for (has_fields, body, expected) in [
            (false, "---\nx", true),
            (false, "\n\n---", true),
            (false, "\r\n---\r\nx", true),
            (false, "--- \nx", true),
            (false, "----", false),
            (false, "Body\n---", false),
            (false, "", false),
            (true, "---\nx", false),
        ] {
            assert_eq!(
                body_error(has_fields, body),
                if expected { refused.clone() } else { None },
                "{has_fields} {body:?}"
            );
        }
    }

    #[test]
    fn json_text_must_parse() {
        assert_eq!(json_error("{ \"a\": [1, 2] }"), None);

        let found = json_error("{ \"a\": ").expect("an error");
        assert_eq!(found.field, "text");
        assert!(found.message.starts_with("Not valid JSON: "), "{found:?}");
    }

    #[test]
    fn a_field_error_has_the_shape_the_page_expects() {
        assert_eq!(
            serde_json::to_value(FieldError::new("name", "Name is required")).unwrap(),
            json!({ "field": "name", "message": "Name is required" })
        );
    }
}
