//! The blocks of a new session, in the order Claude Code assembles them: its own system prompt and tools, the
//! CLAUDE.md files with their imports, the rules without `paths`, the memory index, the listings of skills, agents
//! and MCP servers, and the output style.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, CORE_NOTE, Category, ContentKind};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, Environment};
use crate::list::{Places, file_id, item_places, nested_imports};
use crate::overview::Link;
use crate::scan::{ImportState, Item, ItemType, Scan};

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
    }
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
    })
}
