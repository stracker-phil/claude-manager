//! Fixtures for unit tests and integration tests.

use crate::store::create_private_dir;

/// A fresh private directory standing in for the app's config dir; removed on drop.
pub fn temp_config_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create temp dir");
    create_private_dir(dir.path()).expect("make temp dir private");
    dir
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
