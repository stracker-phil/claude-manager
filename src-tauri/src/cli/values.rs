//! Checks and completes arguments before anything is sent: folders and paths become absolute against the working
//! directory, type names become type ids.

use std::path::{Component, Path, PathBuf};

use crate::scan::{TYPES, type_named};

/// `path` against the working directory, with `.` and `..` folded away (symbolic links stay as they are, as
/// the shell's working directory keeps them).
fn absolute(path: &Path) -> Result<PathBuf, String> {
    let absolute =
        std::path::absolute(path).map_err(|e| format!("can't resolve {}: {e}", path.display()))?;
    let mut folded = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::ParentDir => {
                folded.pop();
            }
            Component::CurDir => {}
            other => folded.push(other),
        }
    }
    Ok(folded)
}

/// An existing folder, made absolute.
pub fn folder(arg: &str) -> Result<PathBuf, String> {
    let path = absolute(Path::new(arg))?;
    if path.is_dir() {
        Ok(path)
    } else {
        Err(format!("no folder at {}", path.display()))
    }
}

/// A path, made absolute.
pub fn path(arg: &str) -> Result<PathBuf, String> {
    absolute(Path::new(arg))
}

/// A type's id from its id or one of its aliases (`mcp`, `server` → `mcp-server`), ignoring case.
pub fn item_type(arg: &str) -> Result<String, String> {
    type_named(arg)
        .map(|info| info.id.to_string())
        .ok_or_else(|| {
            let names: Vec<&str> = TYPES.iter().map(|info| info.id).collect();
            format!("unknown type; use one of {}", names.join(", "))
        })
}

/// Words given as separate arguments, as one text; `None` for none.
pub fn words(words: Vec<String>) -> Option<String> {
    let text = words.join(" ");
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}
