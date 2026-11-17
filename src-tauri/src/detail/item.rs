//! An item's detail: title, lead, property table, body, imports, readable configuration and source.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde_json::Value;

use super::blocks::outline;
use super::config::{hook_groups, server_groups};
use super::markdown;
use super::properties::{Property, PropertyGroup, PropertyValue, field_rows};
use super::settings::readable;
use super::{DetailContext, DetailCost, ImportEntry, ItemDetail, SourceText};
use crate::cost::{self, ContentKind};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, ItemState};
use crate::list::{file_id, import_problem, state_reason, type_icon};
use crate::scan::{Import, Item, ItemType, type_info};

/// The scanned item with id `id`.
pub fn scanned<'a>(context: &DetailContext<'a>, id: &str) -> Option<&'a Item> {
    context.scan.items.iter().find(|item| item.id == id)
}

/// The detail of the item with id `id`, if the environment has it.
pub fn by_id(context: &DetailContext, id: &str) -> Option<ItemDetail> {
    let scanned = scanned(context, id)?;
    let listed = context
        .environment
        .items
        .iter()
        .find(|item| item.id == id)?;
    Some(detail(context, id, scanned, listed))
}

/// The file of the item with id `id`.
pub fn path_of(context: &DetailContext, id: &str) -> Option<PathBuf> {
    scanned(context, id)?.path.clone()
}

/// The item's detail, shown for the row `row_id` (the item's own row or its file's).
pub fn detail(
    context: &DetailContext,
    row_id: &str,
    scanned: &Item,
    listed: &EnvItem,
) -> ItemDetail {
    let home = context.paths.home();
    let winner = listed
        .shadowed_by
        .as_deref()
        .and_then(|id| context.environment.items.iter().find(|item| item.id == id));
    let markdown_body = is_markdown(scanned.item_type);
    let body = if markdown_body {
        markdown::parse(&scanned.body)
    } else {
        Vec::new()
    };
    ItemDetail {
        id: row_id.into(),
        icon: type_icon(scanned.item_type),
        title: scanned.name.clone(),
        kind_label: type_info(scanned.item_type).label.into(),
        source_label: Some(listed.source_label.clone()),
        slug: (!scanned.slug.eq_ignore_ascii_case(&scanned.name)).then(|| scanned.slug.clone()),
        lead: lead(scanned),
        notice: scanned.notice.clone(),
        state_note: state_reason(listed, winner),
        properties: properties(scanned, home),
        cost: Some(cost_of(listed)),
        path: scanned.path.clone(),
        display_path: scanned.path.as_deref().map(|path| tildify(home, path)),
        read_only: scanned.read_only,
        outline: outline(&body),
        body,
        groups: groups(scanned),
        imports: imports(&scanned.id, &scanned.imports, home),
        source: source(scanned, markdown_body),
    }
}

fn is_markdown(item_type: ItemType) -> bool {
    !matches!(
        item_type,
        ItemType::Hook | ItemType::McpServer | ItemType::Settings
    )
}

/// The description as the lead; settings, hooks and servers describe themselves in their rows instead.
fn lead(item: &Item) -> Option<String> {
    let description = item.description.trim();
    (is_markdown(item.item_type) && !description.is_empty()).then(|| description.to_string())
}

/// The fields, then what the scan adds: a rule's paths, a skill's other files, a memory note's date.
fn properties(item: &Item, home: &Path) -> Vec<Property> {
    let mut rows = field_rows(item.item_type, &item.fields);
    if item.item_type == ItemType::Rule
        && !item.paths.is_empty()
        && !rows.iter().any(|row| row.key == "paths")
    {
        rows.push(Property::new(
            "paths",
            "Applies to",
            PropertyValue::code_list(item.paths.clone()),
        ));
    }
    rows.extend(other_files_row(item, home));
    rows.extend(updated_row(item));
    rows
}

/// The item's other files, relative to its folder.
fn other_files_row(item: &Item, home: &Path) -> Option<Property> {
    if item.extra_files.is_empty() {
        return None;
    }
    let folder = item.path.as_deref().and_then(Path::parent);
    let items = item
        .extra_files
        .iter()
        .map(
            |file| match folder.and_then(|folder| file.strip_prefix(folder).ok()) {
                Some(relative) => relative.display().to_string(),
                None => tildify(home, file),
            },
        )
        .collect();
    Some(Property::new(
        "files",
        "Other files",
        PropertyValue::code_list(items),
    ))
}

fn updated_row(item: &Item) -> Option<Property> {
    let updated = item.modified.and_then(DateTime::from_timestamp_millis)?;
    let date = updated
        .with_timezone(&Local)
        .format("%-d %b %Y")
        .to_string();
    Some(Property::new(
        "modified",
        "Updated",
        PropertyValue::text(date),
    ))
}

fn cost_of(item: &EnvItem) -> DetailCost {
    let figure = |tokens: u32| (tokens > 0).then(|| cost::format_tokens(tokens));
    DetailCost {
        every_session: figure(item.cost.every_session),
        when_used: figure(item.cost.when_used),
        counted: item.state == ItemState::Active,
    }
}

fn groups(item: &Item) -> Vec<PropertyGroup> {
    let Some(config) = &item.config else {
        return Vec::new();
    };
    match item.item_type {
        ItemType::Settings => config.as_object().map(readable).unwrap_or_default(),
        ItemType::McpServer => server_groups(config),
        ItemType::Hook => hook_groups(&item.slug, config),
        _ => Vec::new(),
    }
}

/// The imports depth first, with the row ids the list gives them.
fn imports(parent: &str, found: &[Import], home: &Path) -> Vec<ImportEntry> {
    let mut entries = Vec::new();
    collect_imports(parent, found, 0, home, &mut entries);
    entries
}

fn collect_imports(
    parent: &str,
    found: &[Import],
    depth: u32,
    home: &Path,
    entries: &mut Vec<ImportEntry>,
) {
    for import in found {
        let row_id = format!("import:{parent}:{}", import.path.display());
        let problem = import_problem(import.state);
        entries.push(ImportEntry {
            row_id: row_id.clone(),
            file_row_id: file_id(&import.path),
            reference: import.reference.clone(),
            display_path: tildify(home, &import.path),
            depth,
            figure: if problem.is_some() {
                String::new()
            } else {
                cost::compact(cost::estimate(&import.text, ContentKind::Prose))
            },
            problem,
        });
        collect_imports(&row_id, &import.imports, depth + 1, home, entries);
    }
}

/// The raw file of a Markdown item or settings file; a hook's or server's entry as JSON.
fn source(item: &Item, markdown_body: bool) -> Option<SourceText> {
    let (text, language) = match item.item_type {
        ItemType::Hook | ItemType::McpServer => (
            serde_json::to_string_pretty(item.config.as_ref().unwrap_or(&Value::Null)).ok()?,
            "json",
        ),
        _ => (
            fs::read_to_string(item.path.as_deref()?).ok()?,
            if markdown_body { "markdown" } else { "json" },
        ),
    };
    Some(SourceText {
        text,
        language: Some(language.into()),
    })
}
