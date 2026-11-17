//! CLAUDE.md files: their whole text loads, with the files they import.

use std::path::Path;

use super::Scan;
use super::claude_dir::Origin;
use super::imports;
use super::item::{Item, ItemType};

/// What a parent folder's CLAUDE.md is called: `CLAUDE.md in <folder>`.
pub(super) fn parent_folder_name(path: &Path) -> String {
    match path.parent().and_then(Path::file_name) {
        Some(folder) => format!("CLAUDE.md in {}", folder.to_string_lossy()),
        None => path.display().to_string(),
    }
}

/// The CLAUDE.md at `path` with its `slug` and `name`, when the file exists.
pub(super) fn claude_md(scan: &mut Scan, origin: &Origin, path: &Path, slug: &str, name: &str) {
    let Some(text) = scan.read_text(path) else {
        return;
    };
    let mut item = Item::for_file(
        origin.source.clone(),
        ItemType::ClaudeMd,
        path,
        slug.to_string(),
        name.to_string(),
    );
    item.imports = imports::resolve(path, &text, origin.home, &item.id, scan);
    item.body = text;
    scan.items.push(item);
}
