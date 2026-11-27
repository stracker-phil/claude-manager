//! A draft: what the editor holds of a file and how it becomes the file's new text. A Markdown item is its
//! frontmatter fields (by the schema) and its body without leading and trailing blank lines; any other file is
//! its whole text. Composing (`compose`) changes only what the draft changed and checks that the result reads
//! back as drafted.

pub mod body;
mod compose;
mod fields;
pub mod lint;
mod validate;
mod yaml;

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::target::EditKind;
use crate::error::{AppError, AppResult};
use crate::scan::schema::{FieldSpec, schema};
use crate::scan::{Field, ItemType, frontmatter};

pub use compose::compose;
pub use fields::DraftValue;
pub use validate::{FieldError, is_slug};

/// The pseudo-field of a Markdown item's body, for errors and issues about it; the page uses the same names.
pub const BODY_FIELD: &str = "body";
/// The pseudo-field of a file edited as a whole text.
pub const TEXT_FIELD: &str = "text";

/// Larger files aren't edited in the app.
pub const MAX_EDIT_BYTES: u64 = 512 * 1024;
const BOM: char = '\u{feff}';

/// What the editor sends back: the fields and body of a Markdown item, or a file's whole text.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Draft {
    /// Every schema field of the type in order (empty ones included), and the body without its leading and
    /// trailing blank lines.
    Markdown {
        fields: Vec<DraftField>,
        body: String,
    },
    Text {
        text: String,
    },
}

#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DraftField {
    pub key: String,
    pub value: DraftValue,
}

/// The file's text when the app edits it: UTF-8 and at most `MAX_EDIT_BYTES`.
pub fn read(path: &Path) -> AppResult<String> {
    let size = fs::metadata(path)
        .map_err(|e| AppError::NotFound(format!("{} is gone: {e}", path.display())))?
        .len();
    if size > MAX_EDIT_BYTES {
        return Err(AppError::Invalid(format!(
            "Too large to edit here ({} KB)",
            size / 1024
        )));
    }
    let bytes = fs::read(path).map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    String::from_utf8(bytes).map_err(|_| AppError::Invalid("Not a text file".into()))
}

/// How `text` is edited: a Markdown item whose frontmatter doesn't parse is edited as text.
pub fn effective_kind(kind: EditKind, text: &str) -> EditKind {
    match kind {
        EditKind::Markdown(item_type)
            if has_frontmatter(item_type)
                && frontmatter::parse(text, item_type).error.is_some() =>
        {
            EditKind::Text { json: false }
        }
        other => other,
    }
}

fn has_frontmatter(item_type: ItemType) -> bool {
    item_type != ItemType::ClaudeMd
}

/// The schema's fields of a type edited with fields.
pub fn specs(kind: EditKind) -> &'static [FieldSpec] {
    match kind {
        EditKind::Markdown(item_type) => schema().fields(item_type),
        EditKind::Text { .. } => &[],
    }
}

/// The fields `text` has that the schema doesn't know; saving keeps them as they are.
pub fn unknown_fields(kind: EditKind, text: &str) -> Vec<Field> {
    match kind {
        EditKind::Markdown(item_type) if has_frontmatter(item_type) => {
            frontmatter::parse(text, item_type)
                .fields
                .into_iter()
                .filter(|field| schema().field(item_type, &field.key).is_none())
                .collect()
        }
        _ => Vec::new(),
    }
}

/// What the editor starts from for `text`.
pub fn draft_of(kind: EditKind, text: &str) -> Draft {
    match kind {
        EditKind::Markdown(ItemType::ClaudeMd) => Draft::Markdown {
            fields: Vec::new(),
            body: body::shown(&text[bom_len(text)..]),
        },
        EditKind::Markdown(item_type) => {
            let parsed = frontmatter::parse(text, item_type);
            let value = |key: &str| {
                parsed
                    .fields
                    .iter()
                    .find(|field| field.key == key)
                    .map(|field| &field.value)
            };
            Draft::Markdown {
                fields: schema()
                    .fields(item_type)
                    .iter()
                    .map(|spec| DraftField {
                        key: spec.key.clone(),
                        value: DraftValue::of(spec, value(&spec.key)),
                    })
                    .collect(),
                body: body::shown(&parsed.body),
            }
        }
        EditKind::Text { .. } => Draft::Text {
            text: text[bom_len(text)..].replace("\r\n", "\n"),
        },
    }
}

/// The length of `text`'s byte order mark; 0 without one.
fn bom_len(text: &str) -> usize {
    if text.starts_with(BOM) {
        BOM.len_utf8()
    } else {
        0
    }
}

fn mismatch() -> AppError {
    AppError::Invalid("The draft doesn't fit this file".into())
}

/// The value `draft_fields` holds for `key`, if any.
fn drafted<'a>(draft_fields: &'a [DraftField], key: &str) -> Option<&'a DraftValue> {
    draft_fields
        .iter()
        .find(|field| field.key == key)
        .map(|field| &field.value)
}

/// What is wrong with `draft` as the new content of `original`.
pub fn errors(kind: EditKind, original: &str, draft: &Draft) -> AppResult<Vec<FieldError>> {
    match (kind, draft) {
        (EditKind::Text { json }, Draft::Text { text }) => Ok(if json {
            validate::json_error(text).into_iter().collect()
        } else {
            Vec::new()
        }),
        (EditKind::Markdown(item_type), Draft::Markdown { fields, body }) => {
            let before = draft_of(kind, original);
            let Draft::Markdown { fields: before, .. } = before else {
                return Err(mismatch());
            };
            let mut found: Vec<FieldError> = specs(kind)
                .iter()
                .filter_map(|spec| {
                    let old = drafted(&before, &spec.key)?;
                    let value = drafted(fields, &spec.key).unwrap_or(old);
                    let changed = value.normalized() != old.normalized();
                    validate::field_errors(item_type, spec, value, changed)
                })
                .collect();
            if has_frontmatter(item_type) {
                let has_fields = fields.iter().any(|field| !field.value.is_empty())
                    || !unknown_fields(kind, original).is_empty();
                found.extend(validate::body_error(has_fields, body));
            }
            Ok(found)
        }
        _ => Err(mismatch()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::{Value, json};

    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    const SKILL: EditKind = EditKind::Markdown(ItemType::Skill);
    const AGENT: EditKind = EditKind::Markdown(ItemType::Agent);
    const RULE: EditKind = EditKind::Markdown(ItemType::Rule);
    const CLAUDE_MD: EditKind = EditKind::Markdown(ItemType::ClaudeMd);
    const TEXT: EditKind = EditKind::Text { json: false };
    const JSON: EditKind = EditKind::Text { json: true };

    fn text(value: &str) -> DraftValue {
        DraftValue::Text { text: value.into() }
    }

    fn list(values: &[&str]) -> DraftValue {
        DraftValue::List {
            items: values.iter().map(|v| v.to_string()).collect(),
        }
    }

    fn flag(on: Option<bool>) -> DraftValue {
        DraftValue::Flag { on }
    }

    fn field(key: &str, value: DraftValue) -> DraftField {
        DraftField {
            key: key.into(),
            value,
        }
    }

    /// The draft the editor starts from, with `changes` applied to its fields and `body` when given.
    fn drafted(
        kind: EditKind,
        original: &str,
        changes: &[(&str, DraftValue)],
        body: Option<&str>,
    ) -> Draft {
        let Draft::Markdown {
            mut fields,
            body: current,
        } = draft_of(kind, original)
        else {
            panic!("not a Markdown draft");
        };
        for (key, value) in changes {
            fields
                .iter_mut()
                .find(|field| field.key == *key)
                .unwrap_or_else(|| panic!("no field {key}"))
                .value = value.clone();
        }
        Draft::Markdown {
            fields,
            body: body.map_or(current, String::from),
        }
    }

    fn edited(kind: EditKind, original: &str, changes: &[(&str, DraftValue)]) -> String {
        compose(kind, original, &drafted(kind, original, changes, None)).unwrap()
    }

    fn with_body(kind: EditKind, original: &str, body: &str) -> String {
        compose(kind, original, &drafted(kind, original, &[], Some(body))).unwrap()
    }

    fn found_errors(kind: EditKind, original: &str, draft: &Draft) -> Vec<FieldError> {
        errors(kind, original, draft).unwrap()
    }

    fn value_in(composed: &str, item_type: ItemType, key: &str) -> Option<Value> {
        frontmatter::parse(composed, item_type)
            .fields
            .into_iter()
            .find(|field| field.key == key)
            .map(|field| field.value)
    }

    #[test]
    fn an_unchanged_draft_composes_the_file_byte_for_byte() {
        for (kind, original) in [
            (
                SKILL,
                "---\nname: demo\ndescription: Does things\n---\nBody\n",
            ),
            (
                SKILL,
                "---\n# Kept note\nname: \"demo\"\n\ndescription: 'Does: things'   \nowner: me # who\nmodel: sonnet\n---\n\n\nBody  \n\nmore\n\n",
            ),
            (
                SKILL,
                "---\r\nname: demo\r\ndescription: D\r\n---\r\nBody\r\n",
            ),
            (SKILL, "\u{feff}---\nname: demo\n---\nBody\n"),
            (SKILL, "---\nname: demo\n---\nBody"),
            (SKILL, "---\nname: demo\n---\n"),
            (SKILL, "---\n---\nBody\n"),
            (SKILL, "Just a body\n"),
            (SKILL, ""),
            (
                RULE,
                "---\npaths:\n  - \"src/**\"\n  - 'docs/**'\n---\nRule\n",
            ),
            (AGENT, "---\nname: demo\ntools:\n- Read\n- Grep\n---\nB\n"),
            (CLAUDE_MD, "# Title\n\nBody\n"),
            (CLAUDE_MD, "\n\n# Title\n"),
            (CLAUDE_MD, "# Title"),
            (CLAUDE_MD, ""),
            (TEXT, "one\r\ntwo\r\n"),
            (TEXT, "no line break"),
            (TEXT, ""),
            (JSON, "\u{feff}{\n  \"a\": 1\n}\n"),
        ] {
            assert_eq!(
                compose(kind, original, &draft_of(kind, original)).unwrap(),
                original,
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_changed_field_rewrites_only_its_own_lines() {
        let original = "---\n# Maintained by hand\nname: \"release-notes\"\ndescription: Drafts notes   # keep\nowner: docs-team\nmodel: sonnet\n---\nBody\n";

        assert_eq!(
            edited(
                SKILL,
                original,
                &[("description", text("Drafts release notes"))]
            ),
            "---\n# Maintained by hand\nname: \"release-notes\"\ndescription: Drafts release notes\nowner: docs-team\nmodel: sonnet\n---\nBody\n"
        );
    }

    #[test]
    fn a_change_that_only_adds_whitespace_writes_nothing() {
        let original = "---\nname: demo\ndescription: 'Does things'\n---\nBody\n";

        assert_eq!(
            edited(
                SKILL,
                original,
                &[("description", text("  Does things \n"))]
            ),
            original
        );
    }

    #[test]
    fn an_emptied_field_is_removed_with_all_its_lines() {
        let original =
            "---\nname: demo\nallowed-tools:\n  - Read\n  - Grep\nmodel: sonnet\n---\nB\n";

        assert_eq!(
            edited(SKILL, original, &[("allowed-tools", list(&[]))]),
            "---\nname: demo\nmodel: sonnet\n---\nB\n"
        );
        assert_eq!(
            edited(SKILL, original, &[("model", text("  "))]),
            "---\nname: demo\nallowed-tools:\n  - Read\n  - Grep\n---\nB\n"
        );
    }

    #[test]
    fn a_new_field_is_placed_by_the_schema_order() {
        for (kind, original, changes, expected) in [
            (
                SKILL,
                "---\nname: demo\ndescription: D\nowner: me\n---\nB\n",
                vec![("allowed-tools", list(&["Read"]))],
                "---\nname: demo\ndescription: D\nallowed-tools: Read\nowner: me\n---\nB\n",
            ),
            (
                AGENT,
                "---\ndescription: D\n---\nB\n",
                vec![("name", text("demo"))],
                "---\nname: demo\ndescription: D\n---\nB\n",
            ),
            (
                SKILL,
                "---\nowner: me\n---\nB\n",
                vec![("description", text("D"))],
                "---\nowner: me\ndescription: D\n---\nB\n",
            ),
            (
                SKILL,
                "---\ndescription: D\n---\nB\n",
                vec![("name", text("demo")), ("model", text("opus"))],
                "---\nname: demo\ndescription: D\nmodel: opus\n---\nB\n",
            ),
            (
                SKILL,
                "---\nname: demo\n---\nB\n",
                vec![("description", text("D")), ("argument-hint", text("file"))],
                "---\nname: demo\ndescription: D\nargument-hint: file\n---\nB\n",
            ),
            (
                SKILL,
                "---\n---\nBody\n",
                vec![("name", text("demo"))],
                "---\nname: demo\n---\nBody\n",
            ),
        ] {
            assert_eq!(edited(kind, original, &changes), expected, "{original:?}");
        }
    }

    #[test]
    fn a_flag_is_written_as_a_boolean() {
        let original = "---\nname: demo\n---\nB\n";

        let out = edited(
            SKILL,
            original,
            &[("disable-model-invocation", flag(Some(true)))],
        );

        assert_eq!(
            out,
            "---\nname: demo\ndisable-model-invocation: true\n---\nB\n"
        );
    }

    #[test]
    fn a_flag_written_as_text_is_left_alone_until_it_changes() {
        let original = "---\nname: demo\nuser-invocable: 'false'\n---\nB\n";

        assert_eq!(
            edited(SKILL, original, &[("user-invocable", flag(Some(false)))]),
            original
        );
        assert_eq!(
            edited(SKILL, original, &[("user-invocable", flag(Some(true)))]),
            "---\nname: demo\nuser-invocable: true\n---\nB\n"
        );
    }

    #[test]
    fn the_block_goes_when_its_last_field_goes_and_stays_for_unknown_fields() {
        for (original, expected) in [
            (
                "---\npaths:\n  - \"src/**\"\n  - docs/**\n---\n# Rule\n",
                "# Rule\n",
            ),
            ("\u{feff}---\npaths:\n- a\n---\nRule\n", "\u{feff}Rule\n"),
            ("---\r\npaths:\r\n- a\r\n---\r\nRule\r\n", "Rule\r\n"),
            ("---\npaths: a\n---\n\n\n# Rule\n", "# Rule\n"),
            (
                "---\nowner: me\npaths:\n- a\n---\nRule\n",
                "---\nowner: me\n---\nRule\n",
            ),
            (
                "---\n# only a comment stays\npaths:\n- a\n---\nRule\n",
                "---\n# only a comment stays\n---\nRule\n",
            ),
        ] {
            assert_eq!(
                edited(RULE, original, &[("paths", list(&[]))]),
                expected,
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_block_is_created_when_the_file_had_none() {
        for (original, expected) in [
            (
                "Body text\n",
                "---\nname: demo\ndescription: D\n---\n\nBody text\n",
            ),
            (
                "\nBody text\n",
                "---\nname: demo\ndescription: D\n---\n\nBody text\n",
            ),
            (
                "Body\r\n",
                "---\r\nname: demo\r\ndescription: D\r\n---\r\n\r\nBody\r\n",
            ),
            (
                "\u{feff}Body\n",
                "\u{feff}---\nname: demo\ndescription: D\n---\n\nBody\n",
            ),
            ("", "---\nname: demo\ndescription: D\n---\n"),
        ] {
            assert_eq!(
                edited(
                    SKILL,
                    original,
                    &[("name", text("demo")), ("description", text("D"))]
                ),
                expected,
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_comma_separated_field_stays_a_string() {
        let original = "---\nname: demo\ntools: Read, Grep\n---\nB\n";

        let out = edited(
            AGENT,
            original,
            &[("tools", list(&["Read", "Grep", "Edit"]))],
        );

        assert_eq!(
            value_in(&out, ItemType::Agent, "tools"),
            Some(json!("Read, Grep, Edit"))
        );
    }

    #[test]
    fn a_new_comma_separated_field_is_a_string_and_a_new_list_field_is_a_list() {
        let agent = edited(
            AGENT,
            "---\nname: demo\n---\nB\n",
            &[("disallowedTools", list(&["Bash", "Write"]))],
        );
        let rule = edited(RULE, "Text\n", &[("paths", list(&["src/**", "docs/**"]))]);

        assert_eq!(
            value_in(&agent, ItemType::Agent, "disallowedTools"),
            Some(json!("Bash, Write"))
        );
        assert_eq!(rule, "---\npaths:\n  - src/**\n  - docs/**\n---\n\nText\n");
    }

    #[test]
    fn a_yaml_list_stays_a_list_and_keeps_the_lines_of_its_entries() {
        let agent = "---\nname: demo\ntools:\n  - \"Read\"\n  - Grep\n---\nB\n";
        let rule = "---\npaths:\n  - \"src/**\"\n  - 'docs/**'\n  - lib/**\n---\nR\n";

        assert_eq!(
            edited(AGENT, agent, &[("tools", list(&["Read", "Grep", "Edit"]))]),
            "---\nname: demo\ntools:\n  - \"Read\"\n  - Grep\n  - Edit\n---\nB\n"
        );
        assert_eq!(
            edited(RULE, rule, &[("paths", list(&["lib/**", "src/**"]))]),
            "---\npaths:\n  - lib/**\n  - \"src/**\"\n---\nR\n"
        );
        assert_eq!(
            edited(
                RULE,
                "---\npaths:\n  - \"src/**\"\n---\nR\n",
                &[("paths", list(&["src/**", "*.ts"]))]
            ),
            "---\npaths:\n  - \"src/**\"\n  - \"*.ts\"\n---\nR\n"
        );
    }

    #[test]
    fn an_inline_list_is_written_as_a_block_list() {
        let original = "---\nname: demo\ntools: [Read, Grep]\n---\nB\n";

        assert_eq!(
            edited(
                AGENT,
                original,
                &[("tools", list(&["Read", "Grep", "Edit"]))]
            ),
            "---\nname: demo\ntools:\n  - Read\n  - Grep\n  - Edit\n---\nB\n"
        );
    }

    #[test]
    fn the_block_is_written_anew_when_patching_in_place_would_not_read_back() {
        let original = "---\nowner: me\npaths:\n  - src/**\n# note\n  - docs/**\n---\nR\n";

        let out = edited(
            RULE,
            original,
            &[("paths", list(&["src/**", "docs/**", "lib/**"]))],
        );

        assert_eq!(
            out,
            "---\npaths:\n  - src/**\n  - docs/**\n  - lib/**\nowner: me\n---\nR\n"
        );
    }

    #[test]
    fn a_body_edit_keeps_the_blank_lines_around_it() {
        let original = "---\nname: demo\n---\n\nOld\n\n";

        for body in ["New body", "\n\nNew body\n\n"] {
            assert_eq!(
                with_body(SKILL, original, body),
                "---\nname: demo\n---\n\nNew body\n\n",
                "{body:?}"
            );
        }
    }

    #[test]
    fn a_body_edit_keeps_windows_line_endings() {
        assert_eq!(
            with_body(
                SKILL,
                "---\r\nname: demo\r\n---\r\nOld\r\n",
                "Line one\nLine two"
            ),
            "---\r\nname: demo\r\n---\r\nLine one\r\nLine two\r\n"
        );
    }

    #[test]
    fn a_body_that_was_empty_ends_with_a_line_break_once_filled() {
        assert_eq!(
            with_body(SKILL, "---\nname: demo\n---\n", "Now there is text"),
            "---\nname: demo\n---\nNow there is text\n"
        );
    }

    #[test]
    fn a_claude_md_edit_changes_the_body_only() {
        assert_eq!(
            with_body(CLAUDE_MD, "\n# Title\n\nText\n", "# Title\n\nNew text"),
            "\n# Title\n\nNew text\n"
        );
        assert_eq!(
            with_body(CLAUDE_MD, "# Title\r\nText\r\n", "# Title\nNew"),
            "# Title\r\nNew\r\n"
        );
    }

    #[test]
    fn a_claude_md_keeps_its_byte_order_mark_when_the_body_changes() {
        assert_eq!(
            with_body(CLAUDE_MD, "\u{feff}# Title\nText\n", "# Title\nNew"),
            "\u{feff}# Title\nNew\n"
        );
    }

    #[test]
    fn a_file_with_one_windows_line_in_unix_text_stays_unix_when_the_body_changes() {
        let original = "---\nname: demo\n---\nline1\r\nline2\nline3\n";

        assert_eq!(
            with_body(SKILL, original, "line1\nline2\nchanged"),
            "---\nname: demo\n---\nline1\nline2\nchanged\n"
        );
    }

    #[test]
    fn a_field_change_keeps_the_bodys_mixed_line_endings_byte_for_byte() {
        let original = "---\nname: demo\ndescription: D\n---\nline1\r\nline2\nline3\n";

        assert_eq!(
            edited(SKILL, original, &[("description", text("E"))]),
            "---\nname: demo\ndescription: E\n---\nline1\r\nline2\nline3\n"
        );
    }

    #[test]
    fn an_unchanged_text_draft_returns_the_same_bytes_whatever_the_line_endings() {
        for original in [
            "a\r\nb\nc\r\n",
            "a\nb\r\nc\n",
            "\u{feff}a\r\nb\n",
            "{\r\n  \"a\": 1\n}",
        ] {
            assert_eq!(
                compose(TEXT, original, &draft_of(TEXT, original)).unwrap(),
                original,
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_new_field_in_a_mostly_windows_file_gets_windows_line_endings() {
        let original = "---\r\nname: demo\r\n---\r\nBody\r\nmore\r\nx\n";

        assert_eq!(
            edited(SKILL, original, &[("description", text("D"))]),
            "---\r\nname: demo\r\ndescription: D\r\n---\r\nBody\r\nmore\r\nx\n"
        );
    }

    #[test]
    fn an_entry_with_a_top_level_comma_is_added_to_comma_separated_paths_as_a_block_list() {
        let original = "---\npaths: src/**, docs/**\n---\nR\n";

        let out = edited(
            RULE,
            original,
            &[("paths", list(&["src/**", "docs/**", "src/a, src/b"]))],
        );

        assert_eq!(
            value_in(&out, ItemType::Rule, "paths"),
            Some(json!(["src/**", "docs/**", "src/a, src/b"]))
        );
        assert!(out.ends_with("---\nR\n"), "{out}");
    }

    #[test]
    fn a_skill_lacking_name_and_description_saves_a_body_change_without_errors() {
        for original in ["Old\n", "---\nmodel: sonnet\n---\nOld\n"] {
            let draft = drafted(SKILL, original, &[], Some("New"));

            assert_eq!(
                found_errors(SKILL, original, &draft),
                Vec::new(),
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_draft_that_leaves_fields_out_keeps_them_as_they_are() {
        let original = "---\nname: demo\n---\nOld\n";
        let draft = Draft::Markdown {
            fields: Vec::new(),
            body: "New".into(),
        };

        assert_eq!(
            compose(SKILL, original, &draft).unwrap(),
            "---\nname: demo\n---\nNew\n"
        );
    }

    #[test]
    fn a_text_edit_keeps_the_byte_order_mark_and_the_line_endings() {
        for (original, new, expected) in [
            (
                "\u{feff}{\r\n  \"a\": 1\r\n}\r\n",
                "{\n  \"a\": 2\n}\n",
                "\u{feff}{\r\n  \"a\": 2\r\n}\r\n",
            ),
            ("one\ntwo\n", "one\r\nthree\r\n", "one\nthree\n"),
            ("one\n", "", ""),
        ] {
            assert_eq!(
                compose(TEXT, original, &Draft::Text { text: new.into() }).unwrap(),
                expected,
                "{original:?}"
            );
        }
    }

    #[test]
    fn the_editor_starts_from_every_schema_field_in_order_and_the_trimmed_body() {
        let original = "---\nname: demo\ndescription: D\nallowed-tools: Read, Grep\nuser-invocable: 'false'\nowner: me\n---\n\nBody\n\n";

        assert_eq!(
            draft_of(SKILL, original),
            Draft::Markdown {
                fields: vec![
                    field("name", text("demo")),
                    field("description", text("D")),
                    field("argument-hint", text("")),
                    field("allowed-tools", list(&["Read", "Grep"])),
                    field("model", text("")),
                    field("disable-model-invocation", flag(None)),
                    field("user-invocable", flag(Some(false))),
                ],
                body: "Body".into(),
            }
        );
    }

    #[test]
    fn a_claude_md_draft_is_its_body_without_a_byte_order_mark() {
        assert_eq!(
            draft_of(CLAUDE_MD, "\u{feff}\n# Title\r\nText\r\n"),
            Draft::Markdown {
                fields: Vec::new(),
                body: "# Title\nText".into(),
            }
        );
    }

    #[test]
    fn a_text_draft_is_the_whole_text_without_a_byte_order_mark_and_with_unix_endings() {
        assert_eq!(
            draft_of(JSON, "\u{feff}{\r\n}\r\n"),
            Draft::Text {
                text: "{\n}\n".into()
            }
        );
    }

    #[test]
    fn markdown_with_broken_frontmatter_is_edited_as_text() {
        for (kind, original, expected) in [
            (SKILL, "---\nname: [unclosed\n---\nB\n", TEXT),
            (SKILL, "---\nname: demo\nB\n", TEXT),
            (RULE, "---\n- a\n- b\n---\nB\n", TEXT),
            (SKILL, "---\nname: demo\n---\nB\n", SKILL),
            (SKILL, "No frontmatter\n", SKILL),
            (CLAUDE_MD, "---\nx: [\n---\n", CLAUDE_MD),
            (JSON, "{", JSON),
            (TEXT, "---\n", TEXT),
        ] {
            assert_eq!(effective_kind(kind, original), expected, "{original:?}");
        }
    }

    #[test]
    fn fields_the_schema_does_not_know_are_listed_in_file_order() {
        let original = "---\nzeta: 1\nname: demo\nalpha: two\n---\nB\n";

        assert_eq!(
            unknown_fields(SKILL, original),
            vec![
                Field {
                    key: "zeta".into(),
                    value: json!(1)
                },
                Field {
                    key: "alpha".into(),
                    value: json!("two")
                },
            ]
        );
        assert_eq!(unknown_fields(CLAUDE_MD, original), Vec::<Field>::new());
        assert_eq!(unknown_fields(TEXT, original), Vec::<Field>::new());
    }

    #[test]
    fn a_file_edited_as_text_has_no_field_specs() {
        let keys =
            |kind| -> Vec<String> { specs(kind).iter().map(|spec| spec.key.clone()).collect() };

        assert_eq!(keys(RULE), ["paths"]);
        assert_eq!(keys(TEXT), Vec::<String>::new());
        assert_eq!(keys(CLAUDE_MD), Vec::<String>::new());
    }

    #[test]
    fn errors_come_in_schema_order() {
        let original = "---\nname: demo\ndescription: D\n---\nB\n";
        let draft = drafted(
            SKILL,
            original,
            &[
                ("description", text(&"a".repeat(1025))),
                ("name", text("Bad Name")),
            ],
            None,
        );

        assert_eq!(
            found_errors(SKILL, original, &draft),
            vec![
                FieldError::new("name", "Lowercase letters, digits and hyphens only"),
                FieldError::new("description", "At most 1024 characters"),
            ]
        );
    }

    #[test]
    fn an_emptied_required_field_is_an_error() {
        let original = "---\nname: demo\ndescription: D\n---\nB\n";
        let draft = drafted(SKILL, original, &[("name", text(" "))], None);

        assert_eq!(
            found_errors(SKILL, original, &draft),
            vec![FieldError::new("name", "Name is required")]
        );
    }

    #[test]
    fn a_name_the_file_already_had_does_not_block_other_changes() {
        let original = "---\nname: Legacy Name\ndescription: D\n---\nB\n";

        let other_change = drafted(SKILL, original, &[("description", text("E"))], None);
        let renamed = drafted(SKILL, original, &[("name", text("Other Name"))], None);

        assert_eq!(found_errors(SKILL, original, &other_change), Vec::new());
        assert_eq!(
            found_errors(SKILL, original, &renamed),
            vec![FieldError::new(
                "name",
                "Lowercase letters, digits and hyphens only"
            )]
        );
    }

    #[test]
    fn a_draft_that_leaves_fields_out_is_checked_against_the_file() {
        let original = "---\nname: demo\ndescription: D\n---\nB\n";
        let draft = Draft::Markdown {
            fields: Vec::new(),
            body: "New".into(),
        };

        assert_eq!(found_errors(SKILL, original, &draft), Vec::new());
    }

    #[test]
    fn a_body_that_would_read_as_frontmatter_is_an_error_unless_the_file_has_fields() {
        let refused = vec![FieldError::new(
            "body",
            "The body can't start with a `---` line",
        )];
        let body = "---\nx";

        for (original, changes, expected) in [
            ("Rule\n", vec![], refused.clone()),
            ("Rule\n", vec![("paths", list(&["src/**"]))], Vec::new()),
            ("---\nowner: me\n---\nRule\n", vec![], Vec::new()),
            (
                "---\npaths:\n  - a\n---\nRule\n",
                vec![("paths", list(&[]))],
                refused.clone(),
            ),
        ] {
            let draft = drafted(RULE, original, &changes, Some(body));
            assert_eq!(
                found_errors(RULE, original, &draft),
                expected,
                "{original:?}"
            );
        }
        let claude_md = drafted(CLAUDE_MD, "# T\n", &[], Some(body));
        assert_eq!(found_errors(CLAUDE_MD, "# T\n", &claude_md), Vec::new());
    }

    #[test]
    fn json_text_must_stay_valid_and_other_text_is_never_refused() {
        let invalid = Draft::Text { text: "{".into() };
        let valid = Draft::Text { text: "{}".into() };

        let found = found_errors(JSON, "{}", &invalid);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].field, "text");
        assert_eq!(found_errors(JSON, "{}", &valid), Vec::new());
        assert_eq!(found_errors(TEXT, "x", &invalid), Vec::new());
    }

    #[test]
    fn a_draft_of_the_wrong_shape_is_refused() {
        let as_text = Draft::Text { text: "x".into() };
        let as_markdown = Draft::Markdown {
            fields: Vec::new(),
            body: "x".into(),
        };

        assert_eq!(
            errors(SKILL, "B", &as_text).unwrap_err().kind(),
            ErrorKind::Invalid
        );
        assert_eq!(
            compose(SKILL, "B", &as_text).unwrap_err().kind(),
            ErrorKind::Invalid
        );
        assert_eq!(
            errors(TEXT, "B", &as_markdown).unwrap_err().kind(),
            ErrorKind::Invalid
        );
        assert_eq!(
            compose(TEXT, "B", &as_markdown).unwrap_err().kind(),
            ErrorKind::Invalid
        );
    }

    #[test]
    fn drafts_have_the_shape_the_page_expects() {
        let markdown = Draft::Markdown {
            fields: vec![field("name", text("demo")), field("tools", list(&["Read"]))],
            body: "B".into(),
        };
        let expected = json!({
            "kind": "markdown",
            "fields": [
                { "key": "name", "value": { "kind": "text", "text": "demo" } },
                { "key": "tools", "value": { "kind": "list", "items": ["Read"] } },
            ],
            "body": "B",
        });

        assert_eq!(serde_json::to_value(&markdown).unwrap(), expected);
        assert_eq!(serde_json::from_value::<Draft>(expected).unwrap(), markdown);
        let text_draft = Draft::Text { text: "t".into() };
        let expected = json!({ "kind": "text", "text": "t" });
        assert_eq!(serde_json::to_value(&text_draft).unwrap(), expected);
        assert_eq!(
            serde_json::from_value::<Draft>(expected).unwrap(),
            text_draft
        );
    }

    #[test]
    fn reading_refuses_what_the_editor_cannot_hold() {
        let dir = temp_config_dir();
        let path = |name: &str| dir.path().join(name);
        fs::write(path("ok.md"), "text").unwrap();
        fs::write(path("limit.md"), vec![b'a'; MAX_EDIT_BYTES as usize]).unwrap();
        fs::write(path("big.md"), vec![b'a'; MAX_EDIT_BYTES as usize + 1]).unwrap();
        fs::write(path("binary.bin"), b"\xff\xfe\x00").unwrap();

        assert_eq!(read(&path("ok.md")).unwrap(), "text");
        assert_eq!(
            read(&path("limit.md")).unwrap().len(),
            MAX_EDIT_BYTES as usize
        );
        assert_eq!(
            read(&path("big.md")).unwrap_err(),
            AppError::Invalid("Too large to edit here (512 KB)".into())
        );
        assert_eq!(
            read(&path("binary.bin")).unwrap_err(),
            AppError::Invalid("Not a text file".into())
        );
        assert_eq!(
            read(&path("gone.md")).unwrap_err().kind(),
            ErrorKind::NotFound
        );
    }
}
