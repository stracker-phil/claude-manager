//! Files in the config folder: private (0700 folders, 0600 files), app data through `JsonStore`
//! (ADR 0012, ADR 0013): `settings.json` and `keybindings.json` (`settings`), `recents.json` (`recents`),
//! `recent-items.json` (`recent_items`), `ui.json` (`ui`, its pane widths in `panes`), `environment.json` (`open_environment`).

pub mod json_file;
pub mod json_store;
pub mod lenient;
pub mod open_environment;
pub mod panes;
pub mod recent_items;
pub mod recents;
pub mod settings;
pub mod ui;

use std::fs;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::Path;

/// Creates `dir` and its parents with mode 0700 and tightens an existing one that others can read.
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    if fs::metadata(dir)?.permissions().mode() & 0o077 != 0 {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn nested_dirs_are_created_private() {
        let root = temp_config_dir();
        let nested = root.path().join("a/b/c");
        create_private_dir(&nested).unwrap();
        for dir in [root.path().join("a"), root.path().join("a/b"), nested] {
            assert_eq!(mode(&dir), 0o700, "{}", dir.display());
        }
    }

    #[test]
    fn an_existing_readable_dir_is_tightened() {
        let root = temp_config_dir();
        let dir = root.path().join("open");
        fs::create_dir(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        create_private_dir(&dir).unwrap();
        assert_eq!(mode(&dir), 0o700);
    }

    #[test]
    fn an_existing_private_dir_keeps_its_content() {
        let root = temp_config_dir();
        fs::write(root.path().join("file"), "x").unwrap();
        create_private_dir(root.path()).unwrap();
        assert_eq!(fs::read_to_string(root.path().join("file")).unwrap(), "x");
        assert_eq!(mode(root.path()), 0o700);
    }
}
