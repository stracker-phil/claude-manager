use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{AppError, AppResult};

/// Writes a new hidden file beside the target and renames it over the target, so a reader never sees half a file.
pub fn write_file(path: &Path, content: &[u8]) -> AppResult<()> {
    let failed = |e: io::Error| AppError::Io(format!("Couldn't save {}: {e}", path.display()));
    let partial = partial_path(path);
    // `create_new` neither replaces a file nor follows a link someone left under that name.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .map_err(failed)?;
    file.write_all(content)
        .and_then(|()| fs::rename(&partial, path))
        .map_err(|e| {
            let _ = fs::remove_file(&partial);
            failed(e)
        })
}

fn partial_path(path: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{}.{nanos}.partial", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_content_is_written_to_the_target_and_nothing_else_is_left_in_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("session.html");

        write_file(&target, b"<p>Hello</p>").unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"<p>Hello</p>");
        assert_eq!(names_in(dir.path()), ["session.html"]);
    }

    #[test]
    fn an_existing_target_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("session.html");
        fs::write(&target, "old and longer content").unwrap();

        write_file(&target, b"new").unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(names_in(dir.path()), ["session.html"]);
    }

    #[test]
    fn a_sibling_partial_file_of_the_same_stem_is_left_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("session.html");
        let sibling = dir.path().join("session.partial");
        fs::write(&sibling, "someone else's").unwrap();

        write_file(&target, b"export").unwrap();

        assert_eq!(fs::read_to_string(&sibling).unwrap(), "someone else's");
        assert_eq!(names_in(dir.path()), ["session.html", "session.partial"]);
    }

    #[test]
    fn a_target_in_a_missing_folder_is_an_io_error_that_names_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("gone/session.html");

        let err = write_file(&target, b"x").unwrap_err();

        assert!(
            matches!(err, AppError::Io(ref m) if m.contains("gone")),
            "{err:?}"
        );
        assert!(!dir.path().join("gone").exists());
    }
}
