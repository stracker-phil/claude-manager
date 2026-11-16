//! A project's own Claude Code files and the managed settings folder.

use std::path::{Path, PathBuf};

use super::ItemDirs;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectPaths {
    root: PathBuf,
    ceiling: Option<PathBuf>,
}

impl ProjectPaths {
    pub(super) fn new(root: PathBuf, ceiling: Option<PathBuf>) -> Self {
        Self { root, ceiling }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn claude_md(&self) -> PathBuf {
        self.root.join("CLAUDE.md")
    }

    /// The alternative place for the project's CLAUDE.md.
    pub fn dot_claude_md(&self) -> PathBuf {
        self.dot_claude().join("CLAUDE.md")
    }

    /// Project (Only You): kept out of version control.
    pub fn local_claude_md(&self) -> PathBuf {
        self.root.join("CLAUDE.local.md")
    }

    pub fn dot_claude(&self) -> PathBuf {
        self.root.join(".claude")
    }

    pub fn settings(&self) -> PathBuf {
        self.dot_claude().join("settings.json")
    }

    /// Project (Only You) settings.
    pub fn settings_local(&self) -> PathBuf {
        self.dot_claude().join("settings.local.json")
    }

    /// Project-scoped MCP servers.
    pub fn mcp_json(&self) -> PathBuf {
        self.root.join(".mcp.json")
    }

    pub fn rules_dir(&self) -> PathBuf {
        self.dot_claude().join("rules")
    }

    pub fn skills_dir(&self) -> PathBuf {
        self.dot_claude().join("skills")
    }

    pub fn agents_dir(&self) -> PathBuf {
        self.dot_claude().join("agents")
    }

    pub fn commands_dir(&self) -> PathBuf {
        self.dot_claude().join("commands")
    }

    pub fn output_styles_dir(&self) -> PathBuf {
        self.dot_claude().join("output-styles")
    }

    pub fn item_dirs(&self) -> ItemDirs {
        ItemDirs::in_dir(&self.dot_claude())
    }

    /// The CLAUDE.md of each parent folder, nearest first, which Claude Code loads too. The search stops before
    /// the file system root, and before the root of a made-up world.
    pub fn ancestor_claude_mds(&self) -> Vec<PathBuf> {
        self.root
            .ancestors()
            .skip(1)
            .take_while(|dir| dir.parent().is_some() && Some(*dir) != self.ceiling.as_deref())
            .map(|dir| dir.join("CLAUDE.md"))
            .collect()
    }
}

/// The managed settings an administrator deploys; read-only for the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedPaths {
    dir: PathBuf,
}

impl ManagedPaths {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn settings(&self) -> PathBuf {
        self.dir.join("managed-settings.json")
    }

    pub fn claude_md(&self) -> PathBuf {
        self.dir.join("CLAUDE.md")
    }

    pub fn mcp_json(&self) -> PathBuf {
        self.dir.join("managed-mcp.json")
    }

    /// More managed settings files, merged after `managed-settings.json`.
    pub fn settings_d_dir(&self) -> PathBuf {
        self.dir.join("managed-settings.d")
    }

    /// Managed rules, skills, agents, commands and output styles.
    pub fn item_dirs(&self) -> ItemDirs {
        ItemDirs::in_dir(&self.dir.join(".claude"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::ClaudePaths;
    use super::*;

    fn paths(files: &[&str]) -> Vec<PathBuf> {
        files.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn the_real_search_for_parent_claude_mds_stops_before_the_file_system_root() {
        let paths_of_home = ClaudePaths::real(Path::new("/home/demo"));
        let project = paths_of_home.project(Path::new("/home/demo/work/app"));

        assert_eq!(
            project.ancestor_claude_mds(),
            paths(&[
                "/home/demo/work/CLAUDE.md",
                "/home/demo/CLAUDE.md",
                "/home/CLAUDE.md"
            ])
        );
    }

    #[test]
    fn a_worlds_search_stops_before_the_world_root() {
        let project = ClaudePaths::in_world(Path::new("/w")).project(Path::new("/w/projects/app"));

        assert_eq!(
            project.ancestor_claude_mds(),
            paths(&["/w/projects/CLAUDE.md"])
        );
    }

    #[test]
    fn a_project_right_below_the_world_root_has_no_parent_claude_mds() {
        let project = ClaudePaths::in_world(Path::new("/w")).project(Path::new("/w/app"));

        assert_eq!(project.ancestor_claude_mds(), Vec::<PathBuf>::new());
    }

    #[test]
    fn managed_paths_name_the_settings_folder_and_the_item_folders_in_its_dot_claude() {
        let managed = ClaudePaths::in_world(Path::new("/w")).managed();

        assert_eq!(
            managed.settings_d_dir(),
            PathBuf::from("/w/managed/managed-settings.d")
        );
        assert_eq!(
            managed.item_dirs(),
            ItemDirs::in_dir(Path::new("/w/managed/.claude"))
        );
    }

    #[test]
    fn a_projects_item_folders_are_the_ones_in_its_dot_claude() {
        let project = ClaudePaths::in_world(Path::new("/w")).project(Path::new("/w/app"));
        let dirs = project.item_dirs();

        assert_eq!(dirs.rules, project.rules_dir());
        assert_eq!(dirs.skills, project.skills_dir());
        assert_eq!(dirs.agents, project.agents_dir());
        assert_eq!(dirs.commands, project.commands_dir());
        assert_eq!(dirs.output_styles, project.output_styles_dir());
    }
}
