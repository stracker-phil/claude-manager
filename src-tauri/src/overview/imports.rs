//! "Worth a look" for imports: the heaviest files that CLAUDE.md files, rules and the memory index pull into every
//! session.

use std::collections::HashMap;

use super::Link;
use super::insights::{Insight, InsightKind, InsightTone, is_file_loaded_whole};
use crate::cost::{self, ContentKind};
use crate::environment::{EnvItem, Environment};
use crate::list::{NestedImport, Places, file_id, item_places, nested_imports};
use crate::scan::{Import, ImportState, Item};

/// An import that loads into every session from this size on is worth a look.
pub const HEAVY_IMPORT_TOKENS: u32 = 500;
/// The heaviest imports shown.
pub const MAX_HEAVY_IMPORTS: usize = 2;

/// A loaded import, the item it hangs below and its tokens with what it imports.
struct FoundImport<'a> {
    nested: NestedImport<'a>,
    parent: &'a EnvItem,
    tokens: u32,
}

pub(super) fn heavy_imports(
    environment: &Environment,
    scanned: &HashMap<&str, &Item>,
) -> Vec<Insight> {
    let mut found: Vec<FoundImport> = environment
        .items
        .iter()
        .filter(|item| item.loads_every_session() && is_file_loaded_whole(item))
        .filter_map(|item| Some((item, scanned.get(item.id.as_str())?)))
        .flat_map(|(parent, scanned_item)| {
            nested_imports(&parent.id, &scanned_item.imports)
                .into_iter()
                .filter(|nested| nested.import.state == ImportState::Loaded)
                .map(move |nested| FoundImport {
                    tokens: import_tokens(nested.import),
                    nested,
                    parent,
                })
        })
        .filter(|found| found.tokens >= HEAVY_IMPORT_TOKENS)
        .collect();
    found.sort_by_key(|found| std::cmp::Reverse(found.tokens));
    found
        .into_iter()
        .take(MAX_HEAVY_IMPORTS)
        .map(heavy_import)
        .collect()
}

fn heavy_import(found: FoundImport) -> Insight {
    let FoundImport {
        nested,
        parent,
        tokens,
    } = found;
    let import = nested.import;
    Insight {
        key: format!("import:{}", nested.row_id),
        kind: InsightKind::HeavyImport,
        tone: InsightTone::Info,
        text: format!(
            "{} imports {} ({} tokens). It loads in every session.",
            parent.name,
            import.reference,
            cost::format_tokens(tokens),
        ),
        links: vec![Link {
            label: import.reference.clone(),
            detail: parent.name.clone(),
            places: Places {
                item: Some(nested.row_id),
                file: Some(file_id(&import.path)),
                ..item_places(parent)
            },
        }],
    }
}

/// An import's text with every file it imports in turn.
fn import_tokens(import: &Import) -> u32 {
    cost::estimate(&import.text, ContentKind::Prose)
        + import
            .imports
            .iter()
            .filter(|nested| nested.state == ImportState::Loaded)
            .map(import_tokens)
            .sum::<u32>()
}
