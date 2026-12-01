//! Remove: an item the owner keeps goes away as a reviewed plan (ADR 0047). A file, or a skill's whole folder,
//! goes to the Trash; an MCP server or hook is cut out of its JSON file (`json_entry`). History keeps what was
//! removed, so Revert brings it back.

mod json_entry;
pub mod plugin;

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::OpsContext;
use super::source::{folder_files, folders_left, item_of_row, read_file, refuse_real};
use crate::cost::CostContext;
use crate::edits::plan::{CostChange, Plan, PlannedFile, removal_cost};
use crate::edits::target::read_only_reason;
use crate::error::{AppError, AppResult};
use crate::scan::{Item, ItemType, Source, type_info};
use json_entry::{Key, value_at};

/// The plan that removes the item of the row `id`. Errs with `ReadOnly` or `Invalid`, and the reason, when it can't go.
pub fn plan(context: &OpsContext, id: &str) -> AppResult<Plan> {
    refuse_real(context.detail.paths)?;
    let item = item_of_row(context.detail, id)
        .ok_or_else(|| AppError::Invalid("Select an item to remove".into()))?;
    if item.read_only {
        return Err(AppError::ReadOnly(read_only_reason(&item.source)));
    }
    let path = item
        .path
        .clone()
        .ok_or_else(|| AppError::ReadOnly(read_only_reason(&item.source)))?;
    context.writer.check(&path)?;
    let label = type_info(item.item_type).label;
    let (summary, files) = match item.item_type {
        ItemType::McpServer | ItemType::Hook => (
            format!("Remove {label} {}", item.name),
            vec![entry_removal(context, item, &path)?],
        ),
        _ => (
            format!("Move {label} {} to the Trash", item.name),
            file_removal(context, item, &path)?,
        ),
    };
    Ok(Plan {
        summary,
        files,
        cost: cost_of(context, item),
    })
}

fn cost_of(context: &OpsContext, item: &Item) -> Option<CostChange> {
    let listed = context
        .detail
        .environment
        .items
        .iter()
        .find(|listed| listed.id == item.id)?;
    let cost = CostContext {
        project_root: context.detail.selection.project.clone(),
    };
    Some(removal_cost(item, listed, &cost))
}

/// The item's file, or a skill's folder, to the Trash; then the folders below its type's folder it leaves empty.
fn file_removal(context: &OpsContext, item: &Item, file: &Path) -> AppResult<Vec<PlannedFile>> {
    let folder = (item.item_type == ItemType::Skill)
        .then(|| file.parent().map(Path::to_path_buf))
        .flatten();
    let (top, files) = match &folder {
        Some(folder) => (folder.clone(), folder_files(folder, file, false)?),
        None => (
            file.to_path_buf(),
            vec![(file.to_path_buf(), read_file(file, false)?)],
        ),
    };
    for (path, _) in &files {
        context.writer.check(path)?;
    }
    let shown = std::str::from_utf8(&files[0].1).unwrap_or_default();
    let note = match files.len() {
        1 => "Moves to the Trash".to_string(),
        count => format!("Moves to the Trash with its folder · {count} files"),
    };
    let mut planned = vec![PlannedFile::trash(
        &top,
        &files,
        context.display(file),
        shown,
        note,
    )];
    if let Some(type_dir) = context
        .places
        .of_source(context.detail.paths, &item.source)
        .and_then(|place| place.type_dir(item.item_type))
    {
        planned.extend(
            folders_left(None, &top, &type_dir, &[])
                .iter()
                .map(|dir| PlannedFile::remove_dir(dir)),
        );
    }
    Ok(planned)
}

/// The JSON file without the item's entry; every other byte stays.
fn entry_removal(context: &OpsContext, item: &Item, file: &Path) -> AppResult<PlannedFile> {
    let text =
        fs::read_to_string(file).map_err(|e| AppError::Io(format!("{}: {e}", file.display())))?;
    let parsed: Value = serde_json::from_str(&text)
        .map_err(|e| AppError::Invalid(format!("{} isn't valid JSON: {e}", file.display())))?;
    let project = context
        .detail
        .selection
        .project
        .as_ref()
        .map(|root| root.to_string_lossy().into_owned());
    let (keys, entry) = entry_path(item, project.as_deref(), &parsed)?;
    if value_at(&parsed, &entry) != item.config.as_ref() {
        return Err(AppError::Conflict(format!(
            "{} changed since it was read; try again",
            file.display()
        )));
    }
    let after = json_entry::remove(&text, &keys)?;
    Ok(PlannedFile::write(
        file,
        context.display(file),
        &text,
        &after,
    ))
}

/// Where the entry sits in its file: the path to cut, and the path of the entry itself (they differ when a
/// hook's event goes along with its only matcher group).
fn entry_path<'a>(
    item: &'a Item,
    project: Option<&'a str>,
    parsed: &Value,
) -> AppResult<(Vec<Key<'a>>, Vec<Key<'a>>)> {
    if item.item_type == ItemType::Hook {
        let (event, index) = hook_position(item).ok_or_else(entry_gone)?;
        let event_path = vec![Key::Member("hooks"), Key::Member(event)];
        let entry = [event_path.as_slice(), &[Key::Index(index)]].concat();
        let only_group = value_at(parsed, &event_path)
            .and_then(Value::as_array)
            .is_some_and(|groups| groups.len() == 1);
        let cut = if only_group {
            event_path
        } else {
            entry.clone()
        };
        return Ok((cut, entry));
    }
    let mut keys = Vec::new();
    if item.source == Source::ProjectLocal {
        keys.extend([
            Key::Member("projects"),
            Key::Member(project.ok_or_else(entry_gone)?),
        ]);
    }
    keys.extend([Key::Member("mcpServers"), Key::Member(item.slug.as_str())]);
    Ok((keys.clone(), keys))
}

/// A hook's event and the index of its matcher group, from the end of its id (`…#PostToolUse/1`).
fn hook_position(item: &Item) -> Option<(&str, usize)> {
    let (_, position) = item.id.rsplit_once('#')?;
    let (event, index) = position.rsplit_once('/')?;
    Some((event, index.parse().ok()?))
}

fn entry_gone() -> AppError {
    AppError::NotFound("The entry is no longer in the file".into())
}
