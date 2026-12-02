use std::path::Path;

use crate::error::{AppError, AppResult};

/// Writes the export into the folder the owner picked (ADR 0044), atomically: a reader never sees half a file. A
/// replaced file keeps its permission bits; a new one is readable by everyone, like a file saved from any app.
pub fn write_file(path: &Path, content: &[u8]) -> AppResult<()> {
    burrow_core::fs::write_atomic_keeping_mode(path, content, 0o644)
        .map_err(|e| AppError::Io(format!("Couldn't save {}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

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

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_replaced_file_keeps_its_permission_bits() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("session.html");
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();

        write_file(&target, b"new").unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(mode_of(&target), 0o640);
    }

    #[test]
    fn a_new_file_is_readable_by_everyone_within_the_umask() {
        let dir = tempfile::tempdir().unwrap();
        let probe = dir.path().join("probe");
        fs::File::create(&probe).unwrap();
        let umask_allows = mode_of(&probe) | 0o111;
        let target = dir.path().join("session.html");

        write_file(&target, b"export").unwrap();

        assert_eq!(mode_of(&target), 0o644 & umask_allows);
    }

    #[test]
    fn a_failed_write_leaves_no_temp_file_behind() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("session.html");
        fs::create_dir(&target).unwrap();

        let err = write_file(&target, b"x").unwrap_err();

        assert!(
            matches!(err, AppError::Io(ref m) if m.starts_with("Couldn't save ")),
            "{err:?}"
        );
        assert_eq!(names_in(dir.path()), ["session.html"]);
        assert!(target.is_dir());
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
