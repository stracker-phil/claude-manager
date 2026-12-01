//! New File: an empty file in a folder of a location the owner keeps (the profile, the project's `.claude/`, the
//! project's memory), so Files mode lists it right away.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::names::file_name_error;
use super::source::refuse_real;
use super::{OperationCheck, OpsContext};
use crate::detail::file::is_known;
use crate::edits::plan::{Landing, Plan, PlannedFile};
use crate::error::{AppError, AppResult};

/// What the page asks to make: a file named `name` in the folder of the row `row`.
#[derive(Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewFileRequest {
    pub row: String,
    pub name: String,
}

/// What the New File sheet starts from.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewFileForm {
    pub row: String,
    pub folder: PathBuf,
    /// `~/.claude/skills/release-notes`.
    pub display_folder: String,
    pub check: OperationCheck,
}

/// The sheet for a file in the folder of the row `row` (a folder, or the folder a file or item is in).
pub fn form(context: &OpsContext, row: &str) -> AppResult<NewFileForm> {
    let folder = owned_folder(context, row)?;
    let check = check(
        context,
        &NewFileRequest {
            row: row.into(),
            name: String::new(),
        },
    )?;
    Ok(NewFileForm {
        row: row.into(),
        display_folder: context.display(&folder),
        folder,
        check,
    })
}

/// The file `request` would make and what blocks it; nothing is written.
pub fn check(context: &OpsContext, request: &NewFileRequest) -> AppResult<OperationCheck> {
    let folder = owned_folder(context, &request.row)?;
    let mut check = OperationCheck::default();
    let name = request.name.as_str();
    if let Some(message) = file_name_error(name) {
        check.error("name", message);
        return Ok(check);
    }
    let path = folder.join(name);
    check.target = Some(context.display(&path));
    check.target_free(context, "name", &path);
    Ok(check)
}

/// The plan that makes the empty file, shown in the open environment.
pub fn plan(context: &OpsContext, request: &NewFileRequest) -> AppResult<(Plan, Landing)> {
    check(context, request)?.refuse()?;
    let path = owned_folder(context, &request.row)?.join(&request.name);
    let selection = context.places.selection();
    let summary = format!("New file {}", request.name);
    let landing = Landing {
        label: context.display(path.parent().unwrap_or(&path)),
        path: path.clone(),
        profile: selection.profile.clone(),
        project: selection.project.clone(),
        in_current: false,
        message: String::new(),
    }
    .judged(selection, &summary);
    Ok((
        Plan {
            summary,
            files: vec![PlannedFile::create(
                &path,
                context.display(&path),
                "",
                "",
                "New file".into(),
            )],
            cost: None,
        },
        landing,
    ))
}

/// The folder of the row `row`, when it lies in a place the owner keeps and Files mode lists.
fn owned_folder(context: &OpsContext, row: &str) -> AppResult<PathBuf> {
    refuse_real(context.detail.paths)?;
    let folder = folder_of_row(context, row).ok_or_else(|| {
        AppError::Invalid("Select a folder or file in Files mode to add a file next to it".into())
    })?;
    let detail = context.detail;
    let profile = detail.selection.profile(detail.paths);
    let mut bases = vec![profile.dir().to_path_buf()];
    if let Some(project) = &detail.selection.project {
        bases.push(detail.paths.project(project).dot_claude());
        bases.push(profile.memory_dir(project));
    }
    // The policy lets a plugin uninstall write into the plugin cache; nothing new goes there.
    let read_only = detail
        .paths
        .read_only_roots(std::slice::from_ref(&profile))
        .iter()
        .any(|root| folder.starts_with(root));
    let owned = !read_only
        && bases
            .iter()
            .any(|base| folder.starts_with(base) && (folder == *base || is_known(detail, &folder)));
    if !owned || !folder.is_dir() {
        return Err(AppError::ReadOnly(format!(
            "{} isn't a folder of yours that Files mode lists",
            context.display(&folder)
        )));
    }
    context.writer.check(&folder)?;
    Ok(folder)
}

/// A folder row's folder, or the folder a file row or an item's file is in.
fn folder_of_row(context: &OpsContext, row: &str) -> Option<PathBuf> {
    if let Some(path) = row.strip_prefix("folder:") {
        return Some(PathBuf::from(path));
    }
    if let Some(path) = row.strip_prefix("file:") {
        return Path::new(path).parent().map(Path::to_path_buf);
    }
    let item = context
        .detail
        .scan
        .items
        .iter()
        .find(|item| item.id == row)?;
    item.path.as_deref()?.parent().map(Path::to_path_buf)
}
