//! The blocks of a new session in the order Claude Code sends them (`blocks`), each with the text Claude Code puts
//! in (`text.rs`).

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use super::text::{Origin, PreviewSegment, segments};
use crate::cost::{self, Category, ContentKind};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, Environment, ItemState};
use crate::list::{Places, file_id, item_places, nested_imports};
use crate::overview::Link;
use crate::scan::{
    ImportState, Item, ItemType, MEMORY_INDEX_BYTES, MEMORY_INDEX_LINES, Scan, memory_head,
    without_block_comments,
};

/// The window divided by this is the skill listing's share: 1%.
const SKILL_LISTING_DIVISOR: u32 = 100;
/// The hook event whose output joins the context when a session starts.
const SESSION_START_EVENT: &str = "SessionStart";
/// What Claude Code always adds at session start, beside the hooks' output.
const SESSION_START_FACTS: [&str; 3] = [
    "The environment: working folder, git status, platform, shell and OS version",
    "The model and today's date",
    "The instructions of the MCP servers that connect",
];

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
    let mut found = vec![core_block(
        environment.totals.core,
        environment.measure.core_note(),
    )];
    found.extend(loaded(&[ItemType::OutputStyle]).into_iter().map(file));
    found.extend(listing(
        "mcp",
        "MCP tools",
        "Tool names of the servers; a tool's full definition loads when Claude looks it up",
        Category::Mcp,
        &loaded(&[ItemType::McpServer]),
        None,
    ));
    found.extend(listing(
        "agents",
        "Agents",
        "Listed in the Agent tool beside Claude Code's own; the prompt loads when Claude hands work over",
        Category::Agents,
        &loaded(&[ItemType::Agent]),
        None,
    ));
    let skills = loaded(&[ItemType::Skill, ItemType::Command]);
    found.extend(listing(
        "skills",
        "Skills",
        "Listed in the Skill tool beside Claude Code's own; the instructions load when used",
        Category::Skills,
        &skills,
        skills_note(&skills, environment.measure.window),
    ));
    found.extend(loaded(&[ItemType::ClaudeMd]).into_iter().map(file));
    found.extend(loaded(&[ItemType::Rule]).into_iter().map(file));
    found.extend(loaded(&[ItemType::MemoryNote]).into_iter().map(file));
    found.push(session_start_block(environment));
    found
}

/// Claude Code shortens the skill listing when it outgrows its share of the window.
fn skills_note(skills: &[&EnvItem], window: u32) -> Option<String> {
    let tokens: u32 = skills.iter().map(|item| item.cost.every_session).sum();
    (tokens > window / SKILL_LISTING_DIVISOR).then(|| {
        format!(
            "Over 1% of the {} window: Claude Code shortens the listing, the least used skills first.",
            cost::compact(window)
        )
    })
}

/// What only the session start knows: the active SessionStart hooks (never run here) and `SESSION_START_FACTS`.
fn session_start_block(environment: &Environment) -> PreviewBlock {
    let hooks: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| {
            item.item_type == ItemType::Hook
                && item.state == ItemState::Active
                && item.slug == SESSION_START_EVENT
        })
        .collect();
    let mut text: Vec<String> = hooks
        .iter()
        .map(|hook| format!("SessionStart hook output: {}", hook.description))
        .collect();
    text.extend(SESSION_START_FACTS.iter().map(|fact| fact.to_string()));
    PreviewBlock {
        key: "session-start".into(),
        title: "Added at session start".into(),
        subtitle: "Known only when the session starts; the preview runs nothing".into(),
        category: Category::Core,
        tokens: 0,
        amount: "Varies".into(),
        link: None,
        lines: hooks
            .iter()
            .map(|hook| PreviewLine {
                link: Link::for_item(hook),
                amount: "Varies".into(),
                depth: 0,
            })
            .collect(),
        content: vec![PreviewSegment::Text {
            text: text.join("\n"),
        }],
        note: None,
    }
}

fn core_block(tokens: u32, note: String) -> PreviewBlock {
    PreviewBlock {
        key: "core".into(),
        title: Category::Core.label().into(),
        subtitle: note,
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

/// The file's text as Claude Code loads it, with its imports in place; the memory index only as far as Claude
/// Code reads it.
fn file_content(
    item: &EnvItem,
    scanned: &Item,
    home: &Path,
) -> (Vec<PreviewSegment>, Option<String>) {
    let loaded = without_block_comments(&scanned.body);
    let body = loaded.trim();
    let (text, note) = if item.item_type == ItemType::MemoryNote {
        memory_text(body)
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

/// The part of the memory index Claude Code loads, and a note on the lines left out.
fn memory_text(body: &str) -> (&str, Option<String>) {
    let (head, left_out) = memory_head(body);
    let note = (left_out > 0).then(|| {
        format!(
            "Only the first {MEMORY_INDEX_LINES} lines (at most {} KB) load; {left_out} more are left out.",
            MEMORY_INDEX_BYTES / 1024
        )
    });
    (head, note)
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
    note: Option<String>,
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
        note,
    })
}

/// How the tool lists `item`: `- name: description`, a command with its slash.
fn listing_line(item: &EnvItem) -> String {
    let name = if item.item_type == ItemType::Command {
        format!("/{}", item.slug)
    } else {
        item.slug.clone()
    };
    let description = cost::listed_description(item.item_type, &item.description);
    if description.is_empty() {
        format!("- {name}")
    } else {
        format!("- {name}: {description}")
    }
}
