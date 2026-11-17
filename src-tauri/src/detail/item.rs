//! An item's detail: title, lead, property table, body, imports, readable configuration and source.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};
use serde_json::Value;

use super::blocks::outline;
use super::config::{hook_groups, server_groups};
use super::facts::{Issue, body_caption, facts, issues};
use super::links::{new_file_row, skill_files, winner_link};
use super::markdown;
use super::properties::{Property, PropertyGroup, PropertyValue, field_rows};
use super::reasons::{derived_rows, load_reason};
use super::settings::readable;
use super::{DetailContext, DetailCost, ImportEntry, ItemDetail, SourceText, short_path};
use crate::cost::{self, ContentKind};
use crate::edits::draft::lint::{self, Subject};
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, ItemState};
use crate::list::{file_id, import_problem, nested_imports, state_reason, type_icon};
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
    let found = all_issues(context, scanned);
    let display_path = scanned.path.as_deref().map(|path| tildify(home, path));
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
        winner: winner.map(winner_link),
        facts: Some(facts(listed, scanned, &found)),
        issues: found,
        load_reason: load_reason(listed, scanned, home),
        properties: properties(scanned),
        cost: Some(cost_of(listed)),
        path: scanned.path.clone(),
        short_path: display_path.as_deref().map(short_path),
        display_path,
        read_only: scanned.read_only,
        outline: outline(&body),
        body_caption: if markdown_body {
            body_caption(Some(scanned.item_type), &scanned.body)
        } else {
            None
        },
        body,
        files: skill_files(scanned, listed, home),
        new_file_row: new_file_row(scanned),
        groups: groups(scanned),
        imports: imports(&scanned.id, &scanned.imports, home),
        source: source(scanned, markdown_body),
        edit_blocked: None,
    }
}

/// The scan's problems with the item, then the warnings and hints of the validation pass, worst first.
fn all_issues(context: &DetailContext, scanned: &Item) -> Vec<Issue> {
    let mut found = issues(scanned, &context.environment.problems);
    if is_markdown(scanned.item_type) {
        let subject = Subject {
            item_type: scanned.item_type,
            id: &scanned.id,
            slug: &scanned.slug,
            path: scanned.path.as_deref(),
            fields: &scanned.fields,
            body: &scanned.body,
            imports_reported: !scanned.imports.is_empty()
                || matches!(
                    scanned.item_type,
                    ItemType::ClaudeMd | ItemType::Rule | ItemType::MemoryNote
                ),
        };
        found.extend(lint::issues(
            &subject,
            &context.environment.items,
            context.paths.home(),
        ));
    }
    found.sort_by_key(|issue| issue.severity);
    found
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

/// The fields, what Claude Code assumes for unset ones, then what the scan adds: a rule's paths, a memory note's
/// date.
fn properties(item: &Item) -> Vec<Property> {
    let mut rows = field_rows(item.item_type, &item.fields);
    rows.extend(derived_rows(item));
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
    rows.extend(updated_row(item));
    rows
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
    nested_imports(parent, found)
        .into_iter()
        .map(|nested| {
            let import = nested.import;
            let problem = import_problem(import.state);
            ImportEntry {
                row_id: nested.row_id,
                file_row_id: file_id(&import.path),
                reference: import.reference.clone(),
                display_path: tildify(home, &import.path),
                depth: nested.depth,
                figure: if problem.is_some() {
                    String::new()
                } else {
                    cost::compact(cost::estimate(&import.text, ContentKind::Prose))
                },
                problem,
            }
        })
        .collect()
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
