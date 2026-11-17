//! The list's sections: the sidebar selection's items grouped by the other dimension (everything grouped by the
//! mode's own), Files mode's folder trees per location, or one flat list sorted by cost.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::figures::active_cost;
use super::files::Location;
use super::filter::Filter;
use super::labels::section_note;
use super::lines::shared_note;
use super::rows::{RowContext, file_name, folder_row, path_cost, relative};
use super::{ListQuery, ListRow, ListSection};
use crate::environment::EnvItem;
use crate::environment::profiles::tildify;
use crate::scan::{ItemType, Source, TYPES, type_info};
use crate::store::ui::SidebarMode;

const COST_SECTION: &str = "cost";

/// Sources or Types mode.
pub fn item_sections(context: &RowContext, filter: &Filter, query: &ListQuery) -> Vec<ListSection> {
    let items: Vec<&EnvItem> = context
        .environment
        .items
        .iter()
        .filter(|item| in_group(item, query.mode, query.group.as_deref()) && filter.item(item))
        .collect();
    if query.sort_by_cost {
        vec![flat(cost_rows(context, items))]
    } else if grouped_by_type(query.mode, query.group.as_deref()) {
        by_type(context, &items)
    } else {
        by_source(context, &items)
    }
}

/// Whether the sidebar group `group` (everything for `None`) of `mode` holds `item`.
pub fn in_group(item: &EnvItem, mode: SidebarMode, group: Option<&str>) -> bool {
    match (group, mode) {
        (None, _) => true,
        (Some(key), SidebarMode::Types) => type_info(item.item_type).id == key,
        (Some(key), _) => item.source.key() == key,
    }
}

/// Types mode lists everything by type; Sources mode lists a source's items by type.
fn grouped_by_type(mode: SidebarMode, group: Option<&str>) -> bool {
    match mode {
        SidebarMode::Types => group.is_none(),
        _ => group.is_some(),
    }
}

/// Most expensive first, then by name; without group headers each row names its source.
fn cost_rows(context: &RowContext, mut items: Vec<&EnvItem>) -> Vec<ListRow> {
    items.sort_by(|a, b| {
        by_cost(active_cost(a), active_cost(b))
            .then_with(|| sort_key(&a.name).cmp(&sort_key(&b.name)))
    });
    items
        .iter()
        .map(|item| {
            let mut row = context.item_row(item, None);
            row.detail = match row.detail.as_str() {
                "" => item.source_label.clone(),
                detail => format!("{} · {detail}", item.source_label),
            };
            row
        })
        .collect()
}

/// A section per type, in the type table's order.
fn by_type(context: &RowContext, items: &[&EnvItem]) -> Vec<ListSection> {
    TYPES
        .iter()
        .map(|info| {
            let of_type: Vec<&EnvItem> = items
                .iter()
                .copied()
                .filter(|item| item.item_type == info.item_type)
                .collect();
            let (note, rows) = noted_rows(context, &of_type, None);
            section(
                info.id.into(),
                info.plural.into(),
                note,
                of_type.len(),
                rows,
            )
        })
        .collect()
}

/// A section per source, in the order the items name them.
fn by_source(context: &RowContext, items: &[&EnvItem]) -> Vec<ListSection> {
    let mut sources: Vec<&Source> = Vec::new();
    for item in items {
        if !sources.contains(&&item.source) {
            sources.push(&item.source);
        }
    }
    sources
        .into_iter()
        .map(|source| {
            let of_source: Vec<&EnvItem> = items
                .iter()
                .copied()
                .filter(|item| item.source == *source)
                .collect();
            let (note, rows) = noted_rows(
                context,
                &of_source,
                section_note(source, context.environment),
            );
            section(source.key(), source.label(), note, of_source.len(), rows)
        })
        .collect()
}

/// The group's note (`own`, then what two or more of its rows share) and its rows, which leave the shared text out.
fn noted_rows(
    context: &RowContext,
    items: &[&EnvItem],
    own: Option<String>,
) -> (String, Vec<ListRow>) {
    let lines: Vec<_> = items.iter().map(|item| context.line(item)).collect();
    let shared = shared_note(&lines);
    let rows = items
        .iter()
        .flat_map(|item| context.item_rows(item, nests_imports(item.item_type), shared.as_deref()))
        .collect();
    let note = [own, shared]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    (note, rows)
}

/// The context tree: CLAUDE.md files, rules and memory notes show what they import below them.
fn nests_imports(item_type: ItemType) -> bool {
    matches!(
        item_type,
        ItemType::ClaudeMd | ItemType::Rule | ItemType::MemoryNote
    )
}

/// Files mode: a folder tree per location, or every shown file flat by cost.
pub fn file_sections(
    context: &RowContext,
    locations: &[Location],
    filter: &Filter,
    query: &ListQuery,
) -> Vec<ListSection> {
    let shown: Vec<&Location> = locations
        .iter()
        .filter(|location| query.group.as_ref().is_none_or(|key| location.key == *key))
        .collect();
    if query.sort_by_cost {
        let mut files: Vec<(&Location, &PathBuf, (u32, u32))> = shown
            .iter()
            .flat_map(|location| {
                location
                    .shown_files(context, filter)
                    .into_iter()
                    .map(move |path| (*location, path, path_cost(context, path)))
            })
            .collect();
        files.sort_by(|a, b| by_cost(a.2, b.2).then_with(|| a.1.cmp(b.1)));
        let rows = files
            .into_iter()
            .map(|(location, path, _)| {
                // Without the tree, the folder tells two files of the same name apart.
                let mut row = context.file_row(path, file_name(path), 0, location);
                row.detail = folder_text(&location.home, path);
                row
            })
            .collect();
        return vec![flat(rows)];
    }
    shown
        .into_iter()
        .map(|location| {
            let files = location.shown_files(context, filter);
            let rows = tree_rows(context, location, &files);
            section(
                location.key.clone(),
                location.label.clone(),
                location.display_root.clone(),
                files.len(),
                rows,
            )
        })
        .collect()
}

/// The folder a flat file row lives in, as the row's detail.
fn folder_text(home: &Path, path: &Path) -> String {
    path.parent()
        .map(|folder| tildify(home, folder))
        .unwrap_or_default()
}

/// A folder of the tree: its subfolders and files by name.
#[derive(Default)]
struct Folder<'a> {
    folders: BTreeMap<String, Folder<'a>>,
    files: BTreeMap<String, &'a Path>,
}

impl Folder<'_> {
    fn file_count(&self) -> u32 {
        self.files.len() as u32 + self.folders.values().map(Folder::file_count).sum::<u32>()
    }
}

/// Folders first, then files, each by name; files outside the root come first with their whole path.
fn tree_rows(context: &RowContext, location: &Location, files: &[&PathBuf]) -> Vec<ListRow> {
    let mut tree = Folder::default();
    let mut outside = Vec::new();
    for path in files {
        let Some(rel) = relative(&location.root, path) else {
            outside.push(path.as_path());
            continue;
        };
        let parts: Vec<String> = rel
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect();
        let Some((name, folders)) = parts.split_last() else {
            continue;
        };
        let mut folder = &mut tree;
        for part in folders {
            folder = folder.folders.entry(sort_key(part)).or_default();
        }
        folder.files.insert(sort_key(name), path.as_path());
    }
    let mut rows: Vec<ListRow> = outside
        .into_iter()
        .map(|path| context.file_row(path, tildify(&location.home, path), 0, location))
        .collect();
    push_folder(context, location, &tree, &location.root, 0, &mut rows);
    rows
}

fn push_folder(
    context: &RowContext,
    location: &Location,
    folder: &Folder,
    dir: &Path,
    depth: u32,
    rows: &mut Vec<ListRow>,
) {
    for sub in folder.folders.values() {
        let Some(path) = first_file(sub) else {
            continue;
        };
        let sub_dir = folder_at(dir, &path);
        rows.push(folder_row(
            &sub_dir,
            file_name(&sub_dir),
            depth,
            sub.file_count(),
            location,
        ));
        push_folder(context, location, sub, &sub_dir, depth + 1, rows);
    }
    for path in folder.files.values() {
        rows.push(context.file_row(path, file_name(path), depth, location));
    }
}

/// Any file below `folder`, to learn the folder's real path (the tree's keys are lowercased for sorting).
fn first_file(folder: &Folder) -> Option<PathBuf> {
    folder
        .files
        .values()
        .next()
        .map(|file| file.to_path_buf())
        .or_else(|| folder.folders.values().find_map(first_file))
}

/// The child of `dir` that leads to `file`.
fn folder_at(dir: &Path, file: &Path) -> PathBuf {
    let rest = file.strip_prefix(dir).unwrap_or(file);
    match rest.iter().next() {
        Some(first) => dir.join(first),
        None => dir.to_path_buf(),
    }
}

/// Names sort ignoring case; the original follows so two names that differ only in case both stay.
fn sort_key(name: &str) -> String {
    format!("{}\u{0}{name}", name.to_lowercase())
}

/// Most expensive first: every session, then when used.
fn by_cost(a: (u32, u32), b: (u32, u32)) -> std::cmp::Ordering {
    b.0.cmp(&a.0).then(b.1.cmp(&a.1))
}

fn section(
    key: String,
    title: String,
    note: String,
    count: usize,
    rows: Vec<ListRow>,
) -> ListSection {
    ListSection {
        key,
        title: Some(title),
        note: Some(note).filter(|note| !note.is_empty()),
        count: count as u32,
        rows,
    }
}

fn flat(rows: Vec<ListRow>) -> ListSection {
    ListSection {
        key: COST_SECTION.into(),
        title: None,
        note: None,
        count: rows.len() as u32,
        rows,
    }
}
