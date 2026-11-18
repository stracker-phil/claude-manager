//! A made-up world in a temp folder, for the source scanners' tests: `home/.claude` is the default profile,
//! `managed/` the managed settings, any other folder a project.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

use crate::claude_paths::ClaudePaths;
use crate::scan::item::{Item, ItemType};
use crate::scan::{Scan, Target};

pub struct World {
    dir: TempDir,
}

impl World {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("create temp dir"),
        }
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.dir.path().join(relative)
    }

    /// Writes `text` to `relative` (below the world's root), creating its folders.
    pub fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("create folders");
        fs::write(&path, text).expect("write file");
        path
    }

    pub fn write_json(&self, relative: &str, value: &Value) -> PathBuf {
        self.write(relative, &value.to_string())
    }

    /// The default profile, and the project in the folder `project` when given.
    pub fn target(&self, project: Option<&str>) -> Target {
        self.target_in(ClaudePaths::in_world(self.dir.path()), project)
    }

    /// Like `target`, with the managed settings in `home/Library/Application Support/ClaudeCode` as in the demo world.
    pub fn demo_target(&self, project: Option<&str>) -> Target {
        self.target_in(ClaudePaths::demo(self.dir.path()), project)
    }

    fn target_in(&self, paths: ClaudePaths, project: Option<&str>) -> Target {
        let profile = paths.default_profile();
        let project = project.map(|name| paths.project(&self.path(name)));
        Target {
            paths,
            profile,
            project,
        }
    }
}

pub fn of_type(scan: &Scan, item_type: ItemType) -> Vec<&Item> {
    scan.items
        .iter()
        .filter(|item| item.item_type == item_type)
        .collect()
}

pub fn slugs(scan: &Scan, item_type: ItemType) -> Vec<&str> {
    of_type(scan, item_type)
        .into_iter()
        .map(|item| item.slug.as_str())
        .collect()
}

pub fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
