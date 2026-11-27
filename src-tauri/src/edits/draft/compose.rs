//! A draft applied to the file's text: only the frontmatter lines of changed fields are written again (the
//! whole block when that doesn't read back), unknown fields, the byte order mark, the body's surrounding blank
//! lines and the line endings stay, and the result must read back as drafted.

use serde_json::Value;

use super::yaml::{self, FieldEdit};
use super::{
    Draft, DraftField, DraftValue, EditKind, body, bom_len, draft_of, drafted, mismatch,
    unknown_fields,
};
use crate::error::{AppError, AppResult};
use crate::scan::frontmatter::Sections;
use crate::scan::schema::schema;
use crate::scan::{ItemType, frontmatter};

/// The file's new text: `original` with `draft` applied.
pub fn compose(kind: EditKind, original: &str, draft: &Draft) -> AppResult<String> {
    let crlf = body::uses_crlf(original);
    let bom = &original[..bom_len(original)];
    match (kind, draft) {
        (EditKind::Text { .. }, Draft::Text { text }) => {
            if matches!(draft_of(kind, original), Draft::Text { text: before } if before == *text) {
                return Ok(original.to_string());
            }
            Ok(format!("{bom}{}", body::with_line_endings(text, crlf)))
        }
        (
            EditKind::Markdown(ItemType::ClaudeMd),
            Draft::Markdown {
                body: draft_body, ..
            },
        ) => Ok(format!(
            "{bom}{}",
            body::restore(&original[bom.len()..], draft_body, crlf)
        )),
        (
            EditKind::Markdown(item_type),
            Draft::Markdown {
                fields,
                body: draft_body,
            },
        ) => {
            let edits = field_edits(item_type, original, fields);
            for write in [Write::Patch, Write::Rewrite] {
                let composed = with_fields(original, &edits, draft_body, item_type, crlf, write)?;
                if reads_back(item_type, original, &composed, fields, draft_body) {
                    return Ok(composed);
                }
            }
            Err(AppError::Internal(
                "The new frontmatter doesn't read back as edited; nothing was planned".into(),
            ))
        }
        _ => Err(mismatch()),
    }
}

/// The fields whose drafted value differs from the file's, with the value to write (`None`: remove).
fn field_edits(item_type: ItemType, original: &str, draft_fields: &[DraftField]) -> Vec<FieldEdit> {
    let parsed = frontmatter::parse(original, item_type);
    let previous = |key: &str| {
        parsed
            .fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| &f.value)
    };
    schema()
        .fields(item_type)
        .iter()
        .filter_map(|spec| {
            let value = drafted(draft_fields, &spec.key)?;
            let old = DraftValue::of(spec, previous(&spec.key));
            (value.normalized() != old.normalized()).then(|| FieldEdit {
                key: spec.key.clone(),
                value: value.to_yaml(spec, previous(&spec.key)),
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Write {
    /// Only the changed fields' lines.
    Patch,
    /// The whole block from the fields in order.
    Rewrite,
}

fn with_fields(
    original: &str,
    edits: &[FieldEdit],
    draft_body: &str,
    item_type: ItemType,
    crlf: bool,
    write: Write,
) -> AppResult<String> {
    let order: Vec<&str> = schema()
        .fields(item_type)
        .iter()
        .map(|spec| spec.key.as_str())
        .collect();
    match frontmatter::sections(original) {
        None => with_new_block(original, edits, draft_body, &order, crlf),
        Some(sections) => {
            let block = &original[sections.block.clone()];
            let new_block = match write {
                Write::Patch => yaml::patch(block, edits, &order, crlf)?,
                Write::Rewrite => yaml::serialize(&merged(item_type, original, edits), crlf)?,
            };
            let removed = new_block.trim().is_empty() && !edits.is_empty();
            Ok(with_block(
                original, &sections, &new_block, draft_body, crlf, removed,
            ))
        }
    }
}

/// A file without frontmatter: a block opens it when the draft gives it fields.
fn with_new_block(
    original: &str,
    edits: &[FieldEdit],
    draft_body: &str,
    order: &[&str],
    crlf: bool,
) -> AppResult<String> {
    let bom = bom_len(original);
    let block = yaml::patch("", edits, order, crlf)?;
    let body = body::restore(&original[bom..], draft_body, crlf);
    if block.is_empty() {
        return Ok(format!("{}{body}", &original[..bom]));
    }
    let newline = newline(crlf);
    let gap = if body.is_empty() || body.starts_with(['\n', '\r']) {
        ""
    } else {
        newline
    };
    Ok(format!(
        "{}---{newline}{block}---{newline}{gap}{body}",
        &original[..bom]
    ))
}

fn newline(crlf: bool) -> &'static str {
    if crlf { "\r\n" } else { "\n" }
}

/// A file with frontmatter, its block replaced by `new_block`; with the block `removed`, the body without the
/// blank lines that separated it from the block.
fn with_block(
    original: &str,
    sections: &Sections,
    new_block: &str,
    draft_body: &str,
    crlf: bool,
    removed: bool,
) -> String {
    let body = body::restore(&original[sections.body..], draft_body, crlf);
    if removed {
        let bom = &original[..bom_len(original)];
        return format!("{bom}{}", without_leading_blank_lines(&body));
    }
    let closing_line = &original[sections.block.end..sections.body];
    // A file that ends at its closing fence has no line break there for a new body to follow.
    let line_break = if closing_line.ends_with('\n') || body.is_empty() {
        ""
    } else {
        newline(crlf)
    };
    format!(
        "{}{new_block}{closing_line}{line_break}{body}",
        &original[..sections.block.start]
    )
}

fn without_leading_blank_lines(text: &str) -> &str {
    let trimmed = body::trim_blank_lines(text);
    if trimmed.core.is_empty() {
        ""
    } else {
        &text[trimmed.lead.len()..]
    }
}

/// Every field after `edits`: schema fields in schema order, then the unknown ones in file order.
fn merged(item_type: ItemType, original: &str, edits: &[FieldEdit]) -> Vec<(String, Value)> {
    let parsed = frontmatter::parse(original, item_type);
    let known = schema().fields(item_type).iter().filter_map(|spec| {
        let value = match edits.iter().find(|edit| edit.key == spec.key) {
            Some(edit) => edit.value.clone(),
            None => parsed
                .fields
                .iter()
                .find(|field| field.key == spec.key)
                .map(|field| field.value.clone()),
        };
        value.map(|value| (spec.key.clone(), value))
    });
    let unknown = unknown_fields(EditKind::Markdown(item_type), original)
        .into_iter()
        .map(|field| (field.key, field.value));
    known.chain(unknown).collect()
}

/// `composed` parses without error into the drafted fields, the file's unknown fields and the drafted body.
fn reads_back(
    item_type: ItemType,
    original: &str,
    composed: &str,
    draft_fields: &[DraftField],
    draft_body: &str,
) -> bool {
    let parsed = frontmatter::parse(composed, item_type);
    if parsed.error.is_some() {
        return false;
    }
    let kind = EditKind::Markdown(item_type);
    let Draft::Markdown { fields: before, .. } = draft_of(kind, original) else {
        return false;
    };
    let fields_match = schema().fields(item_type).iter().all(|spec| {
        let Some(old) = drafted(&before, &spec.key) else {
            return false;
        };
        let expected = drafted(draft_fields, &spec.key).unwrap_or(old);
        let value = parsed
            .fields
            .iter()
            .find(|f| f.key == spec.key)
            .map(|f| &f.value);
        DraftValue::of(spec, value).normalized() == expected.normalized()
    });
    let unknown_match = unknown_fields(kind, composed) == unknown_fields(kind, original);
    let body_match = body::shown(&parsed.body) == body::shown(draft_body);
    fields_match && unknown_match && body_match
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKILL: EditKind = EditKind::Markdown(ItemType::Skill);

    fn composed_with_body(original: &str, body: &str) -> AppResult<String> {
        let Draft::Markdown { fields, .. } = draft_of(SKILL, original) else {
            panic!("not a Markdown draft");
        };
        compose(
            SKILL,
            original,
            &Draft::Markdown {
                fields,
                body: body.into(),
            },
        )
    }

    #[test]
    fn a_body_added_to_a_file_that_ends_at_its_closing_fence_starts_on_a_new_line() {
        for (original, expected) in [
            (
                "---\nname: x\ndescription: y\n---",
                "---\nname: x\ndescription: y\n---\nHello\n",
            ),
            (
                "---\r\nname: x\r\ndescription: y\r\n---",
                "---\r\nname: x\r\ndescription: y\r\n---\r\nHello\r\n",
            ),
        ] {
            assert_eq!(
                composed_with_body(original, "Hello").unwrap(),
                expected,
                "{original:?}"
            );
        }
    }

    #[test]
    fn a_body_added_after_a_fence_that_ends_in_a_newline_follows_it_directly() {
        assert_eq!(
            composed_with_body("---\nname: x\ndescription: y\n---\n", "Hello").unwrap(),
            "---\nname: x\ndescription: y\n---\nHello\n"
        );
    }
}
