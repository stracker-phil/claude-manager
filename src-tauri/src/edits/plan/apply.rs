//! Applying a plan's changes as safely as files allow: every change is checked against the policy and the planned
//! content before the first write; when a write still fails, the files the plan only added (and the folders made
//! for them) are taken back, and the error says exactly what stays changed.

use std::path::{Path, PathBuf};

use crate::edits::writer::{FileChange, FileWriter, Fingerprint};
use crate::error::{AppError, AppResult};

/// Applies `changes` in order through `writer`; refuses before writing anything when one of them wouldn't go
/// through.
pub fn apply(changes: &[&FileChange], writer: &FileWriter) -> AppResult<()> {
    for change in changes {
        writer.precheck(change)?;
    }
    let mut done: Vec<&FileChange> = Vec::new();
    let mut made_folders: Vec<PathBuf> = Vec::new();
    for change in changes {
        let missing = missing_folders(change);
        if let Err(error) = writer.apply(change) {
            made_folders.extend(missing.into_iter().filter(|folder| folder.is_dir()));
            return Err(stopped(error, &done, &made_folders, writer));
        }
        made_folders.extend(missing);
        done.push(change);
    }
    Ok(())
}

/// The folders a new file's change makes on its way, nearest the root last; none for other changes.
fn missing_folders(change: &FileChange) -> Vec<PathBuf> {
    let path = match change {
        FileChange::Create { path, .. } => path,
        FileChange::Copy { to, .. } => to,
        _ => return Vec::new(),
    };
    path.ancestors()
        .skip(1)
        .take_while(|dir| std::fs::symlink_metadata(dir).is_err())
        .map(Path::to_path_buf)
        .collect()
}

/// The error of the change that failed, saying what the changes before it left behind. When they only added
/// files, those are removed again, and so are the folders made for them once empty.
fn stopped(
    error: AppError,
    done: &[&FileChange],
    made_folders: &[PathBuf],
    writer: &FileWriter,
) -> AppError {
    let undo: Option<Vec<FileChange>> = done.iter().map(|change| undo_of(change)).collect();
    let mut kept: Vec<String> = match undo {
        Some(undo) => done
            .iter()
            .zip(undo.iter())
            .filter(|(_, undo)| writer.apply(undo).is_err())
            .map(|(change, _)| done_text(change))
            .collect(),
        None => done.iter().map(|change| done_text(change)).collect(),
    };
    if kept.is_empty() {
        kept = left_folders(made_folders, writer);
    }
    if kept.is_empty() {
        if done.is_empty() {
            return error;
        }
        return with_message(error, |message| format!("{message}. Nothing was changed."));
    }
    with_message(error, |message| {
        format!(
            "{message}. It stopped there; already done: {}.",
            kept.join("; ")
        )
    })
}

/// Removes the `made` folders deepest first, each only when empty; what stays, as the error lists it.
fn left_folders(made: &[PathBuf], writer: &FileWriter) -> Vec<String> {
    let mut folders = made.to_vec();
    folders.sort_by_key(|folder| std::cmp::Reverse(folder.components().count()));
    folders.dedup();
    folders
        .into_iter()
        .filter(|folder| {
            let removal = FileChange::RemoveDir {
                path: folder.clone(),
            };
            writer.apply(&removal).is_err() || folder.is_dir()
        })
        .map(|folder| format!("made the folder {}", folder.display()))
        .collect()
}

/// The change that takes back a file the plan only added; `None` for a change that altered or removed a file.
fn undo_of(change: &FileChange) -> Option<FileChange> {
    match change {
        FileChange::Create { path, content } => Some(FileChange::Delete {
            path: path.clone(),
            expected: Fingerprint::of(content.as_bytes()),
        }),
        FileChange::Copy { to, expected, .. } => Some(FileChange::Delete {
            path: to.clone(),
            expected: expected.clone(),
        }),
        _ => None,
    }
}

fn done_text(change: &FileChange) -> String {
    match change {
        FileChange::Create { path, .. } => format!("created {}", path.display()),
        FileChange::Write { path, .. } => format!("saved {}", path.display()),
        FileChange::Delete { path, .. } => format!("removed {}", path.display()),
        FileChange::Rename { from, to, .. } => {
            format!("moved {} to {}", from.display(), to.display())
        }
        FileChange::Copy { from, to, .. } => {
            format!("copied {} to {}", from.display(), to.display())
        }
        FileChange::RemoveDir { path } => format!("removed the empty folder {}", path.display()),
    }
}

/// `error` of the same kind with its message rewritten.
fn with_message(error: AppError, rewrite: impl Fn(&str) -> String) -> AppError {
    match error {
        AppError::Io(message) => AppError::Io(rewrite(&message)),
        AppError::Invalid(message) => AppError::Invalid(rewrite(&message)),
        AppError::NotFound(message) => AppError::NotFound(rewrite(&message)),
        AppError::Conflict(message) => AppError::Conflict(rewrite(&message)),
        AppError::ReadOnly(message) => AppError::ReadOnly(rewrite(&message)),
        AppError::Internal(message) => AppError::Internal(rewrite(&message)),
        field @ AppError::InvalidField { .. } => field,
    }
}
