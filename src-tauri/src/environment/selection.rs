//! Which environment is open: a profile folder and an optional project, restored from `recents.json` on start.

use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use super::profiles::tildify;
use crate::claude_paths::{ClaudePaths, Profile};
use crate::scan::Target;
use crate::store::open_environment::OpenEnvironment;
use crate::store::recents::Recents;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Selection {
    pub profile: PathBuf,
    pub project: Option<PathBuf>,
}

impl Selection {
    /// The environment open last; before the first choice the Default profile with the most recent project.
    /// A profile folder that no longer exists falls back to the Default profile, keeping the project; a project
    /// folder that no longer exists leaves no project.
    pub fn restore(paths: &ClaudePaths, open: &OpenEnvironment, recents: &Recents) -> Self {
        let default = paths.default_profile().dir().to_path_buf();
        let (profile, project) = match &open.profile {
            Some(profile) => (profile.clone(), open.project.clone()),
            None => (default.clone(), recents.projects.first().cloned()),
        };
        Self {
            profile: if profile.is_dir() { profile } else { default },
            project: project.filter(|project| project.is_dir()),
        }
    }

    pub fn profile(&self, paths: &ClaudePaths) -> Profile {
        paths.profile(&self.profile)
    }

    pub fn target(&self, paths: &ClaudePaths) -> Target {
        Target {
            paths: paths.clone(),
            profile: self.profile(paths),
            project: self.project.as_deref().map(|root| paths.project(root)),
        }
    }
}

/// A project folder as pickers show it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub path: PathBuf,
    /// The folder name.
    pub name: String,
    /// `~/work/northwind-notes`.
    pub display_path: String,
}

impl ProjectInfo {
    pub fn new(paths: &ClaudePaths, root: &Path) -> Self {
        Self {
            path: root.to_path_buf(),
            name: root
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| root.display().to_string()),
            display_path: tildify(paths.home(), root),
        }
    }
}

/// The recent projects whose folders still exist, most recent first.
pub fn recent_projects(paths: &ClaudePaths, recents: &Recents) -> Vec<ProjectInfo> {
    recents
        .projects
        .iter()
        .filter(|project| project.is_dir())
        .map(|project| ProjectInfo::new(paths, project))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;
    use crate::test_support::temp_config_dir;

    struct World {
        _dir: tempfile::TempDir,
        paths: ClaudePaths,
    }

    impl World {
        fn new() -> Self {
            let dir = temp_config_dir();
            let paths = ClaudePaths::in_world(dir.path());
            Self { _dir: dir, paths }
        }

        fn folder(&self, relative: &str) -> PathBuf {
            let path = self.paths.home().join(relative);
            fs::create_dir_all(&path).unwrap();
            path
        }

        fn missing(&self, relative: &str) -> PathBuf {
            self.paths.home().join(relative)
        }

        fn default_profile(&self) -> PathBuf {
            self.paths.default_profile().dir().to_path_buf()
        }

        fn restore(&self, open: OpenEnvironment, recents: &Recents) -> Selection {
            Selection::restore(&self.paths, &open, recents)
        }
    }

    fn open(profile: Option<&Path>, project: Option<&Path>) -> OpenEnvironment {
        OpenEnvironment {
            profile: profile.map(Path::to_path_buf),
            project: project.map(Path::to_path_buf),
        }
    }

    fn recent(projects: &[&PathBuf]) -> Recents {
        Recents {
            projects: projects.iter().map(|p| (*p).clone()).collect(),
            profiles: Vec::new(),
        }
    }

    #[test]
    fn before_the_first_choice_the_default_profile_opens_with_the_most_recent_project() {
        let world = World::new();
        let newest = world.folder("work/newest");
        let older = world.folder("work/older");

        let selection = world.restore(OpenEnvironment::default(), &recent(&[&newest, &older]));

        assert_eq!(
            selection,
            Selection {
                profile: world.default_profile(),
                project: Some(newest),
            }
        );
    }

    #[test]
    fn before_the_first_choice_and_without_recents_nothing_but_the_default_profile_opens() {
        let world = World::new();

        assert_eq!(
            world.restore(OpenEnvironment::default(), &Recents::default()),
            Selection {
                profile: world.default_profile(),
                project: None,
            }
        );
    }

    #[test]
    fn before_the_first_choice_a_missing_most_recent_project_leaves_no_project() {
        let world = World::new();
        let gone = world.missing("work/gone");
        let older = world.folder("work/older");

        let selection = world.restore(OpenEnvironment::default(), &recent(&[&gone, &older]));

        assert_eq!(selection.project, None);
    }

    #[test]
    fn the_environment_open_last_is_restored_whatever_the_recents_say() {
        let world = World::new();
        let work = world.folder(".claude-work");
        let chosen = world.folder("work/chosen");
        let newest = world.folder("work/newest");

        let selection = world.restore(open(Some(&work), Some(&chosen)), &recent(&[&newest]));

        assert_eq!(
            selection,
            Selection {
                profile: work,
                project: Some(chosen),
            }
        );
    }

    #[test]
    fn a_profile_chosen_without_a_project_restores_without_one() {
        let world = World::new();
        let work = world.folder(".claude-work");
        let newest = world.folder("work/newest");

        let selection = world.restore(open(Some(&work), None), &recent(&[&newest]));

        assert_eq!(
            selection,
            Selection {
                profile: work,
                project: None,
            }
        );
    }

    #[test]
    fn a_missing_profile_falls_back_to_the_default_profile_and_keeps_the_project() {
        let world = World::new();
        let gone = world.missing(".claude-gone");
        let project = world.folder("work/app");

        let selection = world.restore(open(Some(&gone), Some(&project)), &Recents::default());

        assert_eq!(
            selection,
            Selection {
                profile: world.default_profile(),
                project: Some(project),
            }
        );
    }

    #[test]
    fn a_missing_project_falls_back_to_no_project() {
        let world = World::new();
        let work = world.folder(".claude-work");
        let gone = world.missing("work/gone");

        let selection = world.restore(open(Some(&work), Some(&gone)), &Recents::default());

        assert_eq!(
            selection,
            Selection {
                profile: work,
                project: None,
            }
        );
    }

    #[test]
    fn the_selection_names_the_profile_and_project_a_scan_reads() {
        let world = World::new();
        let work = world.folder(".claude-work");
        let project = world.folder("work/app");
        let selection = Selection {
            profile: work.clone(),
            project: Some(project.clone()),
        };

        let target = selection.target(&world.paths);

        assert_eq!(target.profile.dir(), work);
        assert!(!target.profile.is_default());
        assert_eq!(target.project.unwrap().root(), project);
        assert_eq!(
            Selection {
                profile: world.default_profile(),
                project: None,
            }
            .target(&world.paths)
            .project,
            None
        );
    }

    #[test]
    fn recent_projects_keep_their_order_and_drop_folders_that_are_gone() {
        let world = World::new();
        let first = world.folder("work/first");
        let gone = world.missing("work/gone");
        let last = world.folder("work/last");

        let listed = recent_projects(&world.paths, &recent(&[&first, &gone, &last]));

        assert_eq!(
            listed,
            [
                ProjectInfo {
                    path: first,
                    name: "first".into(),
                    display_path: "~/work/first".into(),
                },
                ProjectInfo {
                    path: last,
                    name: "last".into(),
                    display_path: "~/work/last".into(),
                },
            ]
        );
    }

    #[test]
    fn a_project_outside_the_home_folder_shows_its_full_path() {
        let world = World::new();
        let root = world._dir.path().join("elsewhere/app");

        let info = ProjectInfo::new(&world.paths, &root);

        assert_eq!(info.name, "app");
        assert_eq!(info.display_path, root.display().to_string());
    }

    #[test]
    fn a_project_serializes_with_camel_case_fields() {
        let world = World::new();
        let root = world.folder("work/northwind-notes");

        assert_eq!(
            serde_json::to_value(ProjectInfo::new(&world.paths, &root)).unwrap(),
            json!({
                "path": root,
                "name": "northwind-notes",
                "displayPath": "~/work/northwind-notes",
            })
        );
    }
}
