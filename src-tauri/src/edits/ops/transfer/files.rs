//! The files a transfer plans: the copies first (the item's file with its new text), then for a move the sources
//! and the folders it empties. Every copy must land inside the chosen place.

use std::path::PathBuf;

use super::Operation;
use super::evaluate::TargetFiles;
use super::rewrite::new_text;
use crate::edits::ops::OpsContext;
use crate::edits::ops::places::{Place, outside};
use crate::edits::ops::source::{SourceItem, folders_left};
use crate::edits::plan::PlannedFile;
use crate::error::{AppError, AppResult};
use crate::scan::ItemType;

pub fn planned_files(
    context: &OpsContext,
    operation: Operation,
    source: &SourceItem,
    place: &Place,
    item_type: ItemType,
    name: &str,
    target: &TargetFiles,
) -> AppResult<Vec<PlannedFile>> {
    let verb = match operation {
        Operation::Duplicate => "Copied from",
        Operation::Move | Operation::Rename => "Moved from",
        Operation::Convert => "Converted from",
    };
    let new_text = source
        .text()
        .map(|text| new_text(operation, source, name, text))
        .transpose()?;
    let mut files = Vec::new();
    for (index, (from, bytes)) in source.files.iter().enumerate() {
        let to = match (&source.folder, &target.folder) {
            (Some(folder), Some(target_folder)) if index > 0 => {
                target_folder.join(from.strip_prefix(folder).unwrap_or(from))
            }
            _ => target.file.clone(),
        };
        if !place.holds(item_type, &to) {
            return Err(AppError::Invalid(outside(place)));
        }
        let note = format!("{verb} {}", context.display(from));
        let display = context.display(&to);
        files.push(match (index, source.text(), &new_text) {
            (0, Some(text), Some(after)) if text != after => {
                PlannedFile::create(&to, display, text, after, note)
            }
            _ => PlannedFile::copy(from, &to, display, bytes, note),
        });
    }
    if operation.removes_source() {
        files.extend(
            source
                .files
                .iter()
                .map(|(path, bytes)| PlannedFile::delete(path, bytes)),
        );
        if let Some(type_dir) = source
            .place
            .as_ref()
            .and_then(|place| place.type_dir(source.item_type()))
        {
            let inner: Vec<PathBuf> = source.files.iter().map(|(path, _)| path.clone()).collect();
            files.extend(
                folders_left(source.folder.as_deref(), &source.file, &type_dir, &inner)
                    .iter()
                    .map(|dir| PlannedFile::remove_dir(dir)),
            );
        }
    }
    Ok(files)
}
