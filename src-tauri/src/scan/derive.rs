//! What a Markdown item takes from its file besides the fields themselves: description, a rule's globs, and the
//! slug and name a skill or agent declares. The scan and `reparse` both go through here, so an edited item reads
//! as the scan would read it.

use super::claude_dir::first_line;
use super::frontmatter::{self, Parsed};
use super::item::{Item, ItemType};
use super::names::humanize;
use super::sources::memory::{INDEX, INDEX_NAME};

/// Fills `item` from its file's `parsed` frontmatter and body. `own_slug` is the slug its place gives it (folder,
/// file or relative path, with a plugin's namespace); a skill or agent goes by its declared `name` instead.
pub(super) fn fill(item: &mut Item, parsed: Parsed, own_slug: String, namespace: Option<&str>) {
    let declared = frontmatter::text(&parsed.fields, "name");
    item.description = frontmatter::text(&parsed.fields, "description");
    item.fields = parsed.fields;
    item.body = parsed.body;
    item.slug = match item.item_type {
        ItemType::Skill | ItemType::Agent if !declared.is_empty() => match namespace {
            Some(namespace) => format!("{namespace}:{declared}"),
            None => declared.clone(),
        },
        _ => own_slug,
    };
    item.name = humanize(&item.slug);
    match item.item_type {
        ItemType::Rule => {
            item.paths = frontmatter::list(&item.fields, "paths");
            item.description = first_line(&item.body);
        }
        ItemType::Command if item.description.is_empty() => {
            item.description = first_line(&item.body);
        }
        ItemType::MemoryNote if item.slug == INDEX => item.name = INDEX_NAME.into(),
        ItemType::OutputStyle | ItemType::MemoryNote if !declared.is_empty() => {
            item.name = declared;
        }
        _ => {}
    }
}
