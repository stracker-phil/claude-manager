//! A file row's detail: the item the file stands for, or the file's own text (Markdown rendered, anything else as
//! code). Only files the environment knows are read.

use std::fs;
use std::path::Path;

use super::blocks::{Block, outline};
use super::facts::body_caption;
use super::{DetailContext, ItemDetail, SourceText, item, markdown, not_found, short_path};
use crate::environment::EnvItem;
use crate::environment::profiles::tildify;
use crate::error::AppResult;
use crate::list::{Icon, Location, file_role, import_problem, locations};
use crate::scan::{Import, Item, ItemType, Scan};

/// Larger files show a note instead of their text.
const MAX_SHOWN_BYTES: u64 = 512 * 1024;

/// A file of Files mode: the item it stands for (a settings file before its hooks), else its text.
pub fn file_row(context: &DetailContext, id: &str, path: &Path) -> AppResult<ItemDetail> {
    if let Some((scanned, listed)) = item_of_file(context, path) {
        return Ok(item::detail(context, id, scanned, listed));
    }
    let listed = listed_in(context, path);
    if !listed.is_empty() {
        let names: Vec<&str> = listed.iter().map(|item| item.name.as_str()).collect();
        let note = format!("Defines {}", names.join(", "));
        return Ok(file_detail(context, id, path, Some(note), None));
    }
    let location = location_of(context, path);
    if location.is_none() && !in_scan(context.scan, path) {
        return Err(not_found(id));
    }
    let role = file_role(context.environment, context.scan, path, location.as_ref());
    Ok(file_detail(
        context,
        id,
        path,
        Some(role),
        location.as_ref(),
    ))
}

fn listed_in<'a>(context: &DetailContext<'a>, path: &Path) -> Vec<&'a EnvItem> {
    context
        .environment
        .items
        .iter()
        .filter(|item| item.path.as_deref() == Some(path))
        .collect()
}

/// The item a file stands for: a settings file for itself (not its hooks), a file of one item for that item.
pub fn item_of_file<'a>(
    context: &DetailContext<'a>,
    path: &Path,
) -> Option<(&'a Item, &'a EnvItem)> {
    let listed = listed_in(context, path);
    let shown = listed
        .iter()
        .find(|item| item.item_type == ItemType::Settings)
        .or(listed.first().filter(|_| listed.len() == 1))?;
    Some((item::scanned(context, &shown.id)?, shown))
}

/// The Files mode location that lists `path`.
pub fn location_of(context: &DetailContext, path: &Path) -> Option<Location> {
    locations(context.paths, context.selection, context.scan)
        .into_iter()
        .find(|location| location.files.iter().any(|file| file == path))
}

/// The item that imports `path`, directly or through another import.
pub fn importer_of<'a>(context: &DetailContext<'a>, path: &Path) -> Option<&'a Item> {
    context
        .scan
        .items
        .iter()
        .find(|item| find_import(&item.imports, path).is_some())
}

/// A file a CLAUDE.md, rule or memory note imports.
pub fn import_row(context: &DetailContext, id: &str, path: &Path) -> AppResult<ItemDetail> {
    let import = context
        .scan
        .items
        .iter()
        .find_map(|item| find_import(&item.imports, path))
        .ok_or_else(|| not_found(id))?;
    let mut detail = file_detail(context, id, path, import_problem(import.state), None);
    // A broken import's state note already says what is wrong with it.
    if detail.state_note.is_some() && !path.exists() {
        detail.notice = None;
    }
    if detail.state_note.is_none() {
        detail.load_reason =
            importer_of(context, path).map(|importer| format!("Imported by {}", importer.name));
    }
    Ok(detail)
}

/// The environment reads `path`, or `path` is a folder at or below a location's root that holds its files.
pub fn is_known(context: &DetailContext, path: &Path) -> bool {
    in_scan(context.scan, path)
        || locations(context.paths, context.selection, context.scan)
            .iter()
            .any(|location| {
                location.files.iter().any(|file| file == path)
                    || (path.starts_with(&location.root)
                        && location.files.iter().any(|file| file.starts_with(path)))
            })
}

fn in_scan(scan: &Scan, path: &Path) -> bool {
    scan.items.iter().any(|item| {
        item.path.as_deref() == Some(path)
            || item.extra_files.iter().any(|file| file == path)
            || find_import(&item.imports, path).is_some()
    })
}

fn find_import<'a>(imports: &'a [Import], path: &Path) -> Option<&'a Import> {
    imports.iter().find_map(|import| {
        if import.path == path {
            Some(import)
        } else {
            find_import(&import.imports, path)
        }
    })
}

fn file_detail(
    context: &DetailContext,
    id: &str,
    path: &Path,
    state_note: Option<String>,
    location: Option<&Location>,
) -> ItemDetail {
    let (body, source, problem) = match read_text(path) {
        Ok(text) => shown_text(path, text),
        Err(problem) => (Vec::new(), None, Some(problem)),
    };
    let display_path = tildify(context.paths.home(), path);
    let body_caption = source
        .as_ref()
        .and_then(|source| body_caption(None, &source.text));
    ItemDetail {
        id: id.into(),
        icon: Icon::File,
        title: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string()),
        kind_label: "File".into(),
        source_label: location.map(|location| location.label.clone()),
        slug: None,
        lead: None,
        notice: problem,
        state_note,
        winner: None,
        facts: None,
        issues: Vec::new(),
        load_reason: None,
        properties: Vec::new(),
        cost: None,
        path: Some(path.to_path_buf()),
        short_path: Some(short_path(&display_path)),
        display_path: Some(display_path),
        read_only: location.is_some_and(Location::is_read_only),
        outline: outline(&body),
        body_caption,
        body,
        files: Vec::new(),
        new_file_row: None,
        groups: Vec::new(),
        imports: Vec::new(),
        source,
        edit_blocked: None,
    }
}

/// The file's text, or why it can't be shown.
fn read_text(path: &Path) -> Result<String, String> {
    let size = fs::metadata(path)
        .map_err(|_| "The file is missing.".to_string())?
        .len();
    if size > MAX_SHOWN_BYTES {
        return Err(format!("Too large to show ({} KB).", size / 1024));
    }
    let bytes = fs::read(path).map_err(|e| format!("Can't read the file: {e}"))?;
    String::from_utf8(bytes).map_err(|_| "Not a text file.".to_string())
}

/// Markdown as blocks with its source; anything else as one code block.
fn shown_text(path: &Path, text: String) -> (Vec<Block>, Option<SourceText>, Option<String>) {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(extension.as_str(), "md" | "markdown") {
        let blocks = markdown::parse(&text);
        let source = SourceText {
            text,
            language: Some("markdown".into()),
        };
        return (blocks, Some(source), None);
    }
    let language = match extension.as_str() {
        "sh" | "bash" | "zsh" => Some("shell".to_string()),
        "" | "txt" => None,
        other => Some(other.to_string()),
    };
    let code = Block::Code {
        language,
        text: text.trim_end_matches('\n').to_string(),
    };
    (vec![code], None, None)
}
