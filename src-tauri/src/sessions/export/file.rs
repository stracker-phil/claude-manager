use std::fs;
use std::io;
use std::path::Path;

use crate::error::{AppError, AppResult};

/// Writes beside the target and renames over it, so a reader never sees half a file.
pub fn write_file(path: &Path, content: &[u8]) -> AppResult<()> {
    let failed = |e: io::Error| AppError::Io(format!("Couldn't save {}: {e}", path.display()));
    let partial = path.with_extension("partial");
    fs::write(&partial, content).map_err(failed)?;
    fs::rename(&partial, path).map_err(|e| {
        let _ = fs::remove_file(&partial);
        failed(e)
    })
}
