//! The blocks of a new session, in the order Claude Code assembles them: its own system prompt and tools, the
//! CLAUDE.md files with their imports, the rules without `paths`, the memory index, the listings of skills, agents
//! and MCP servers, and the output style. Each block carries the text Claude Code puts in (`text.rs`).

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use super::text::{Origin, PreviewSegment, segments};
use crate::cost::{self, CORE_NOTE, Category, ContentKind};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, Environment};
use crate::list::{Places, file_id, item_places, nested_imports};
use crate::overview::Link;
use crate::scan::{ImportState, Item, ItemType, MEMORY_INDEX_LINES, Scan};

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PreviewBlock {
    /// Stable across reads: `core`, an item id, `skills`, `agents`, `mcp`.
    pub key: String,
    pub title: String,
    /// Where it comes from or how Claude Code lists it.
    pub subtitle: String,
    pub category: Category,
    pub tokens: u32,
    /// `≈ 1.2k`.
    pub amount: String,
    /// The item it is, for a file; a listing's items are its lines.
    pub link: Option<Link>,
    /// A file's imports, or a listing's items.
    pub lines: Vec<PreviewLine>,
    /// The text the session gets: a file's with its imports in place, or the listing as the tool shows it.
    pub content: Vec<PreviewSegment>,
    /// What the text leaves out: `Only the first 200 lines load; 12 more are left out.`
    pub note: Option<String>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PreviewLine {
    pub link: Link,
    /// `420`.
    pub amount: String,
    /// Nesting below the block (imports of imports).
    pub depth: u32,
}

/// The blocks of `environment` in session order; `scan` holds the imports.
pub fn blocks(environment: &Environment, scan: &Scan, home: &Path) -> Vec<PreviewBlock> {
    let scanned = scan.by_id();
    let loaded = |types: &[ItemType]| -> Vec<&EnvItem> {
        environment
            .items
            .iter()
            .filter(|item| item.loads_every_session() && types.contains(&item.item_type))
            .collect()
    };
    let file = |item: &EnvItem| file_block(item, scanned.get(item.id.as_str()).copied(), home);
    let mut found = vec![core_block(environment.totals.core)];
    found.extend(loaded(&[ItemType::ClaudeMd]).into_iter().map(file));
    found.extend(loaded(&[ItemType::Rule]).into_iter().map(file));
    found.extend(loaded(&[ItemType::MemoryNote]).into_iter().map(file));
    found.extend(listing(
        "skills",
        "Skills",
        "Listed in the Skill tool; the instructions load when used",
        Category::Skills,
        &loaded(&[ItemType::Skill, ItemType::Command]),
    ));
    found.extend(listing(
        "agents",
        "Agents",
        "Listed in the Agent tool; the prompt loads when Claude hands work over",
        Category::Agents,
        &loaded(&[ItemType::Agent]),
    ));
    found.extend(listing(
        "mcp",
        "MCP tools",
        "Tool lists of the servers; their full definitions are known once they run",
        Category::Mcp,
        &loaded(&[ItemType::McpServer]),
    ));
    found.extend(loaded(&[ItemType::OutputStyle]).into_iter().map(file));
    found
}

fn core_block(tokens: u32) -> PreviewBlock {
    PreviewBlock {
        key: "core".into(),
        title: Category::Core.label().into(),
        subtitle: CORE_NOTE.into(),
        category: Category::Core,
        tokens,
        amount: cost::format_tokens(tokens),
        link: None,
        lines: Vec::new(),
        content: Vec::new(),
        note: None,
    }
}

/// A file that loads whole, with its imports as lines.
fn file_block(item: &EnvItem, scanned: Option<&Item>, home: &Path) -> PreviewBlock {
    let path = item
        .path
        .as_deref()
        .map(|path| tildify(home, path))
        .unwrap_or_default();
    let lines = scanned
        .map(|scanned| import_lines(item, scanned))
        .unwrap_or_default();
    let (content, note) = scanned
        .map(|scanned| file_content(item, scanned, home))
        .unwrap_or_default();
    PreviewBlock {
        key: item.id.clone(),
        title: item.name.clone(),
        subtitle: [item.source_label.as_str(), path.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · "),
        category: cost::category_of(item.item_type).unwrap_or(Category::ContextFiles),
        tokens: item.cost.every_session,
        amount: cost::format_tokens(item.cost.every_session),
        link: Some(Link::for_item(item)),
        lines,
        content,
        note,
    }
}

/// The file's text with its imports in place; the memory index only as far as Claude Code reads it.
fn file_content(
    item: &EnvItem,
    scanned: &Item,
    home: &Path,
) -> (Vec<PreviewSegment>, Option<String>) {
    let body = scanned.body.trim();
    let (text, note) = if item.item_type == ItemType::MemoryNote {
        first_lines(body, MEMORY_INDEX_LINES)
    } else {
        (body, None)
    };
    let places = item_places(item);
    let origin = Origin {
        row: &item.id,
        places: &places,
        home,
    };
    let content = segments(text, &scanned.imports, &origin, &mut HashSet::new());
    (content, note)
}

/// The first `limit` lines of `text`, and a note on the ones left out.
fn first_lines(text: &str, limit: usize) -> (&str, Option<String>) {
    let Some((end, _)) = text.match_indices('\n').nth(limit - 1) else {
        return (text, None);
    };
    let left_out = text[end + 1..].lines().count();
    let note = format!("Only the first {limit} lines load; {left_out} more are left out.");
    (&text[..end], Some(note))
}

/// The loaded imports of `item`, nested as in the list.
fn import_lines(item: &EnvItem, scanned: &Item) -> Vec<PreviewLine> {
    nested_imports(&item.id, &scanned.imports)
        .into_iter()
        .filter(|nested| nested.import.state == ImportState::Loaded)
        .map(|nested| PreviewLine {
            link: Link {
                label: nested.import.reference.clone(),
                detail: String::new(),
                places: Places {
                    item: Some(nested.row_id),
                    file: Some(file_id(&nested.import.path)),
                    ..item_places(item)
                },
            },
            amount: cost::compact(cost::estimate(&nested.import.text, ContentKind::Prose)),
            depth: nested.depth,
        })
        .collect()
}

/// One block listing `items` the way a tool lists what Claude can call; none without items.
fn listing(
    key: &str,
    title: &str,
    subtitle: &str,
    category: Category,
    items: &[&EnvItem],
) -> Option<PreviewBlock> {
    if items.is_empty() {
        return None;
    }
    let tokens = items.iter().map(|item| item.cost.every_session).sum();
    Some(PreviewBlock {
        key: key.into(),
        title: format!("{title} ({})", items.len()),
        subtitle: subtitle.into(),
        category,
        tokens,
        amount: cost::format_tokens(tokens),
        link: None,
        lines: items
            .iter()
            .map(|item| PreviewLine {
                link: Link::for_item(item),
                amount: cost::compact(item.cost.every_session),
                depth: 0,
            })
            .collect(),
        content: vec![PreviewSegment::Text {
            text: items
                .iter()
                .map(|item| listing_line(item))
                .collect::<Vec<_>>()
                .join("\n"),
        }],
        note: None,
    })
}

/// How the tool lists `item`: `- name: description`, a command with its slash.
fn listing_line(item: &EnvItem) -> String {
    let name = if item.item_type == ItemType::Command {
        format!("/{}", item.slug)
    } else {
        item.slug.clone()
    };
    if item.description.is_empty() {
        format!("- {name}")
    } else {
        format!("- {name}: {}", item.description)
    }
}
