//! The writer's changes that move whole folders along: copying a file (a skill's other files, or content the
//! history kept), listing a folder's files and removing a folder a move left empty.

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::{FINDER_FILE, Fingerprint, create_with, io_error, name_of};
use crate::error::{AppError, AppResult};

/// A new file `to` with the bytes `from` holds, when they are still the planned ones, and the permissions `mode`
/// (`None`: those of `from`).
pub(super) fn copy(
    from: &Path,
    to: &Path,
    expected: &Fingerprint,
    mode: Option<u32>,
) -> AppResult<()> {
    let content = match fs::read(from) {
        Ok(content) => content,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(AppError::Conflict(format!(
                "{} was deleted since the change was planned",
                name_of(from)
            )));
        }
        Err(e) => return Err(io_error(from)(e)),
    };
    if Fingerprint::of(&content) != *expected {
        return Err(AppError::Conflict(format!(
            "{} changed since the change was planned",
            name_of(from)
        )));
    }
    let mode = match mode {
        Some(mode) => mode,
        None => fs::metadata(from)
            .map_err(io_error(from))?
            .permissions()
            .mode(),
    } & 0o777;
    create_with(to, &content, Some(mode))
}

/// Every file and link below `dir` (links not followed), Finder's file left out.
pub(super) fn files_in(dir: &Path, into: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name() == FINDER_FILE {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files_in(&path, into)?;
        } else {
            into.push(path);
        }
    }
    Ok(())
}

/// Removes `path` when it is a folder (not a link to one) holding nothing but Finder's file.
pub(super) fn remove_empty_dir(path: &Path) -> AppResult<()> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if !meta.is_dir() {
        return Ok(());
    }
    let names: Vec<String> = fs::read_dir(path)
        .map_err(io_error(path))?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    if names.iter().any(|name| name != FINDER_FILE) {
        return Ok(());
    }
    if !names.is_empty() {
        fs::remove_file(path.join(FINDER_FILE)).map_err(io_error(path))?;
    }
    match fs::remove_dir(path) {
        Ok(()) => Ok(()),
        // Something landed in it meanwhile: it stays.
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
        Err(e) => Err(io_error(path)(e)),
    }
}
