//! Fixtures for unit tests and integration tests.

pub use burrow_core::test_util::temp_config_dir;

/// A folder that refuses new files (mode 0o500) while this guard lives; the mode is restored on drop so the
/// temp folder can be cleaned even when an assertion fails.
pub struct ReadOnlyFolder(std::path::PathBuf);

impl ReadOnlyFolder {
    pub fn lock(dir: &std::path::Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        Self(dir.to_path_buf())
    }
}

impl Drop for ReadOnlyFolder {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
    }
}

/// The open environment for `selection`, its Connectors already listed by the stand-in `claude mcp list`.
pub fn listed_environment(
    paths: &crate::claude_paths::ClaudePaths,
    selection: crate::environment::selection::Selection,
) -> crate::environment::session::EnvironmentState {
    let state = crate::environment::session::EnvironmentState::new(selection);
    if let Some(claim) = state.claim_listing() {
        state.list_connectors(paths, &super::fakes::StandInMcpList, claim);
    }
    state
}
