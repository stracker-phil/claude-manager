//! Where the writer may write: absolute paths without `..`, outside the read-only folders, and nowhere at all
//! while a debug build reads the real Claude Code files.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::claude_paths::{ClaudePaths, Profile};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WritePolicy {
    RefuseAll,
    ReadOnlyRoots {
        roots: Vec<PathBuf>,
        /// Files and folders inside `roots` that stay writable.
        writable: Vec<PathBuf>,
    },
}

impl WritePolicy {
    /// Writes anywhere except inside `read_only_roots`.
    pub fn new(read_only_roots: Vec<PathBuf>) -> Self {
        Self::ReadOnlyRoots {
            roots: read_only_roots,
            writable: Vec::new(),
        }
    }

    /// Refuses every write.
    pub fn refuse_all() -> Self {
        Self::RefuseAll
    }

    /// The managed settings and the plugins of `profiles` are read-only, except what a plugin uninstall writes
    /// (ADR 0048); everything is when `paths` is.
    pub fn for_paths(paths: &ClaudePaths, profiles: &[Profile]) -> Self {
        if paths.read_only() {
            Self::refuse_all()
        } else {
            Self::ReadOnlyRoots {
                roots: paths.read_only_roots(profiles),
                writable: paths.plugin_install_paths(profiles),
            }
        }
    }

    pub fn check(&self, path: &Path) -> AppResult<()> {
        plain(path)?;
        let (roots, writable) = match self {
            Self::RefuseAll => {
                return Err(AppError::ReadOnly(
                    "The real Claude Code files are read-only in this build".into(),
                ));
            }
            Self::ReadOnlyRoots { roots, writable } => (roots, writable),
        };
        let real = resolved(path);
        if !is_excepted(writable, path, &real)
            && roots.iter().any(|root| is_within(root, path, &real))
        {
            return Err(AppError::ReadOnly(format!(
                "{} is in a read-only location",
                path.display()
            )));
        }
        Ok(())
    }
}

/// `path` is absolute and has no `..`; `invalid` otherwise.
pub fn plain(path: &Path) -> AppResult<()> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(AppError::Invalid(format!(
            "{} is not an absolute path without `..`",
            path.display()
        )));
    }
    Ok(())
}

/// Whether `path`, or its symlink-resolved form `resolved`, lies inside `root` or the folder `root` links to.
fn is_within(root: &Path, path: &Path, resolved: &Path) -> bool {
    path.starts_with(root)
        || resolved.starts_with(root)
        || resolved.starts_with(resolved_root(root))
}

/// Whether `path` lies inside one of the `writable` exceptions, `real` (its symlink-resolved form) included.
fn is_excepted(writable: &[PathBuf], path: &Path, real: &Path) -> bool {
    writable
        .iter()
        .any(|allowed| path.starts_with(allowed) && real.starts_with(resolved(allowed)))
}

fn resolved_root(root: &Path) -> PathBuf {
    fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf())
}

/// `path` with symlinks resolved in its nearest existing ancestor, so a link can't lead into a read-only folder.
pub fn resolved(path: &Path) -> PathBuf {
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = fs::canonicalize(existing) {
            return rest.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    fn kind(policy: &WritePolicy, path: &Path) -> Option<ErrorKind> {
        policy.check(path).err().map(|e| e.kind())
    }

    #[test]
    fn relative_and_parent_directory_paths_are_invalid() {
        let policy = WritePolicy::new(Vec::new());

        for path in [
            "note.md",
            "./note.md",
            "a/b.md",
            "/work/../etc/note.md",
            "/work/app/..",
        ] {
            assert_eq!(
                kind(&policy, Path::new(path)),
                Some(ErrorKind::Invalid),
                "{path}"
            );
        }
    }

    #[test]
    fn an_invalid_path_is_reported_before_the_refusal_of_everything() {
        assert_eq!(
            kind(&WritePolicy::refuse_all(), Path::new("relative.md")),
            Some(ErrorKind::Invalid)
        );
    }

    #[test]
    fn absolute_paths_outside_the_read_only_roots_are_allowed() {
        let dir = temp_config_dir();
        let root = dir.path().join("managed");
        let policy = WritePolicy::new(vec![root]);

        for path in [
            dir.path().join("profile/CLAUDE.md"),
            dir.path().join("managed-extra/file.md"),
            dir.path().join("new/deep/file.md"),
        ] {
            assert_eq!(kind(&policy, &path), None, "{}", path.display());
        }
    }

    #[test]
    fn paths_inside_a_read_only_root_are_refused_whether_or_not_they_exist() {
        let dir = temp_config_dir();
        let root = dir.path().join("managed");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("managed-settings.json"), "{}").unwrap();
        let policy = WritePolicy::new(vec![root.clone()]);

        for path in [
            root.join("managed-settings.json"),
            root.join("new.json"),
            root.join("sub/deeper/new.json"),
            root.clone(),
        ] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn a_symlinked_parent_into_a_read_only_root_is_refused() {
        let dir = temp_config_dir();
        let root = dir.path().join("plugins");
        fs::create_dir_all(&root).unwrap();
        let link = dir.path().join("shortcut");
        symlink(&root, &link).unwrap();
        let policy = WritePolicy::new(vec![root]);

        for path in [link.join("new.md"), link.join("sub/new.md")] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn a_read_only_root_reached_through_a_symlink_is_still_read_only() {
        let dir = temp_config_dir();
        let real = dir.path().join("real-plugins");
        fs::create_dir_all(&real).unwrap();
        let link_root = dir.path().join("plugins");
        symlink(&real, &link_root).unwrap();
        let policy = WritePolicy::new(vec![link_root]);

        assert_eq!(
            kind(&policy, &real.join("new.md")),
            Some(ErrorKind::ReadOnly)
        );
    }

    #[test]
    fn a_policy_that_refuses_all_refuses_every_absolute_path() {
        let dir = temp_config_dir();

        assert_eq!(
            kind(&WritePolicy::refuse_all(), &dir.path().join("note.md")),
            Some(ErrorKind::ReadOnly)
        );
    }

    #[test]
    fn a_policy_without_read_only_roots_allows_every_absolute_path() {
        let dir = temp_config_dir();

        assert_eq!(
            kind(&WritePolicy::new(Vec::new()), &dir.path().join("a.md")),
            None
        );
    }

    #[test]
    fn managed_settings_plugins_and_synced_skills_of_the_open_profiles_are_read_only() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let work = paths.profile(&paths.home().join(".claude-work"));
        let policy = WritePolicy::for_paths(&paths, &[paths.default_profile(), work.clone()]);

        for path in [
            paths.managed().settings(),
            paths
                .default_profile()
                .plugins_dir()
                .join("marketplaces/x.md"),
            work.plugins_dir().join("known_marketplaces.json"),
            paths
                .default_profile()
                .synced_skills_dir()
                .join("deploy/SKILL.md"),
            work.synced_skills_dir().join("deploy/new.md"),
        ] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
        for path in [
            paths.default_profile().settings(),
            work.claude_md(),
            paths.default_profile().skills_dir().join("a/SKILL.md"),
        ] {
            assert_eq!(kind(&policy, &path), None, "{}", path.display());
        }
    }

    #[test]
    fn uninstall_writes_are_allowed_inside_the_read_only_plugins_folder() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let profile = paths.default_profile();
        let policy = WritePolicy::for_paths(&paths, &[profile.clone()]);

        for path in [
            profile.installed_plugins(),
            profile.plugin_cache().join("market/tool/1.0.0/file.md"),
            profile.plugin_cache(),
        ] {
            assert_eq!(kind(&policy, &path), None, "{}", path.display());
        }
        for path in [
            profile.known_marketplaces(),
            profile.plugins_dir().join("marketplaces/x/file"),
            profile.plugins_dir().join("installed_plugins.json.bak"),
        ] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn a_link_in_the_plugin_cache_into_the_marketplaces_is_refused() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let profile = paths.default_profile();
        let marketplaces = profile.plugins_dir().join("marketplaces");
        fs::create_dir_all(&marketplaces).unwrap();
        fs::create_dir_all(profile.plugin_cache()).unwrap();
        let link = profile.plugin_cache().join("shortcut");
        symlink(&marketplaces, &link).unwrap();
        let policy = WritePolicy::for_paths(&paths, &[profile]);

        for path in [link.join("x/file"), link.join("new.md")] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn plugins_of_a_profile_that_is_not_open_are_writable() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let work = paths.profile(&paths.home().join(".claude-work"));
        let policy = WritePolicy::for_paths(&paths, &[paths.default_profile()]);

        assert_eq!(kind(&policy, &work.plugins_dir().join("x.md")), None);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn when_the_real_files_are_read_only_every_path_is_refused() {
        let dir = temp_config_dir();
        let paths = ClaudePaths::for_build(dir.path(), dir.path(), true);
        let policy = WritePolicy::for_paths(&paths, &[paths.default_profile()]);

        assert_eq!(policy, WritePolicy::refuse_all());
        for path in [
            paths.default_profile().settings(),
            dir.path().join("anywhere.md"),
        ] {
            assert_eq!(
                kind(&policy, &path),
                Some(ErrorKind::ReadOnly),
                "{}",
                path.display()
            );
        }
    }
}
