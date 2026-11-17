//! The item's text at its new place: a skill's or agent's declared `name` follows a new name; a command becomes a
//! skill with a name and a description.

use super::Operation;
use crate::edits::draft::{self, Draft, DraftValue};
use crate::edits::ops::source::SourceItem;
use crate::edits::target::EditKind;
use crate::error::{AppError, AppResult};
use crate::scan::ItemType;
use crate::scan::names::humanize;

/// Why Convert can't start from a command's text.
pub const UNPARSED: &str = "Its frontmatter doesn't parse; fix it before converting";

/// Whether `text` reads as a skill's frontmatter and body, as Convert needs.
pub fn parses_as_skill(text: &str) -> bool {
    let kind = EditKind::Markdown(ItemType::Skill);
    draft::effective_kind(kind, text) == kind
}

/// The item's file's text once it is `name`; as it is when the name stays.
pub fn new_text(
    operation: Operation,
    source: &SourceItem,
    name: &str,
    text: &str,
) -> AppResult<String> {
    match (operation, source.item_type()) {
        (Operation::Convert, _) => as_skill(source, name, text),
        _ if name == source.name => Ok(text.to_string()),
        (_, item_type @ (ItemType::Skill | ItemType::Agent)) => {
            with_declared_name(item_type, text, name)
        }
        _ => Ok(text.to_string()),
    }
}

/// `text` with its `name` field set to `name`, when it declares one; else as it is (the folder or file names it).
fn with_declared_name(item_type: ItemType, text: &str, name: &str) -> AppResult<String> {
    let kind = EditKind::Markdown(item_type);
    if draft::effective_kind(kind, text) != kind {
        return Ok(text.to_string());
    }
    let Draft::Markdown { mut fields, body } = draft::draft_of(kind, text) else {
        return Ok(text.to_string());
    };
    let Some(field) = fields.iter_mut().find(|field| field.key == "name") else {
        return Ok(text.to_string());
    };
    if field.value.is_empty() {
        return Ok(text.to_string());
    }
    field.value = DraftValue::Text { text: name.into() };
    draft::compose(kind, text, &Draft::Markdown { fields, body })
}

/// A command's text as a skill's: its fields kept, `name` set, and a description (the skill lists it in every
/// session) taken from the command's, its first line or its name.
fn as_skill(source: &SourceItem, name: &str, text: &str) -> AppResult<String> {
    if !parses_as_skill(text) {
        return Err(AppError::Invalid(UNPARSED.into()));
    }
    let kind = EditKind::Markdown(ItemType::Skill);
    let Draft::Markdown { mut fields, body } = draft::draft_of(kind, text) else {
        return Err(AppError::Internal("A skill's draft has fields".into()));
    };
    let description = match source.item.description.trim() {
        "" => humanize(name),
        found => found.to_string(),
    };
    for field in &mut fields {
        match field.key.as_str() {
            "name" => field.value = DraftValue::Text { text: name.into() },
            "description" if field.value.is_empty() => {
                field.value = DraftValue::Text {
                    text: description.clone(),
                }
            }
            _ => {}
        }
    }
    draft::compose(kind, text, &Draft::Markdown { fields, body })
}
