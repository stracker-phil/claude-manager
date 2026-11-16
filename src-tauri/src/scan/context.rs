//! CLAUDE.md files: their whole text loads, with the files they import.

use std::path::Path;

use super::Scan;
use super::claude_dir::Origin;
use super::imports;
use super::item::{Item, ItemType};

/// The CLAUDE.md at `path`, shown as `slug`, when the file exists.
pub(super) fn claude_md(scan: &mut Scan, origin: &Origin, path: &Path, slug: &str) {
    let Some(text) = scan.read_text(path) else {
        return;
    };
    let mut item = Item::for_file(
        origin.source.clone(),
        ItemType::ClaudeMd,
        path,
        slug.to_string(),
        slug.to_string(),
    );
    item.imports = imports::resolve(path, &text, origin.home, &item.id, scan);
    item.body = text;
    scan.items.push(item);
}
