//! Which environment is open: a profile folder and an optional project, restored from `recents.json` on start.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use super::profiles::tildify;
use crate::claude_paths::{ClaudePaths, Profile};
use crate::scan::{Target, json_quietly};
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

/// The projects the profile ran Claude Code in (`.claude.json` → `projects`), newest `lastStartTime` first; a
/// project without one comes last. Folders that are gone are left out.
pub fn profile_projects(profile: &Profile) -> Vec<PathBuf> {
    let Some(projects) = json_quietly(&profile.global_config())
        .and_then(|global| global.get("projects")?.as_object().cloned())
    else {
        return Vec::new();
    };
    let mut found: Vec<(i64, PathBuf)> = projects
        .iter()
        .map(|(path, state)| {
            let started = state.get("lastStartTime").and_then(Value::as_i64);
            (started.unwrap_or(i64::MIN), PathBuf::from(path))
        })
        .filter(|(_, path)| path.is_absolute() && path.is_dir())
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, path)| path).collect()
}

/// The `recent` projects whose folders still exist, then the profile's (`profile_projects`); each once.
pub fn known_projects(recent: &[PathBuf], profile_projects: &[PathBuf]) -> Vec<PathBuf> {
    let mut known: Vec<PathBuf> = Vec::new();
    for project in recent.iter().filter(|project| project.is_dir()) {
        if !known.contains(project) {
            known.push(project.clone());
        }
    }
    for project in profile_projects {
        if !known.contains(project) {
            known.push(project.clone());
        }
    }
    known
}

/// The recent projects that still exist, most recent first, then the ones `profile` ran Claude Code in.
pub fn recent_projects(
    paths: &ClaudePaths,
    recents: &Recents,
    profile: &Profile,
) -> Vec<ProjectInfo> {
    known_projects(&recents.projects, &profile_projects(profile))
        .iter()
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

        let listed = recent_projects(
            &world.paths,
            &recent(&[&first, &gone, &last]),
            &world.paths.default_profile(),
        );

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

    impl World {
        fn write_global_config(&self, text: &str) {
            fs::create_dir_all(self.paths.home()).unwrap();
            fs::write(self.paths.default_profile().global_config(), text).unwrap();
        }
    }

    #[test]
    fn a_profiles_projects_come_newest_start_first_and_those_without_a_start_time_last() {
        let world = World::new();
        let old = world.folder("work/old");
        let new = world.folder("work/new");
        let unknown_b = world.folder("work/unknown-b");
        let unknown_a = world.folder("work/unknown-a");
        world.write_global_config(
            &json!({ "projects": {
                (unknown_b.to_string_lossy()): {},
                (old.to_string_lossy()): { "lastStartTime": 1_000 },
                (unknown_a.to_string_lossy()): { "lastStartTime": "yesterday" },
                (new.to_string_lossy()): { "lastStartTime": 2_000 },
            } })
            .to_string(),
        );

        let listed = profile_projects(&world.paths.default_profile());

        assert_eq!(listed, [new, old, unknown_a, unknown_b]);
    }

    #[test]
    fn a_profiles_projects_leave_out_folders_that_are_gone_and_relative_keys() {
        let world = World::new();
        let kept = world.folder("work/kept");
        let gone = world.missing("work/gone");
        world.write_global_config(
            &json!({ "projects": {
                (gone.to_string_lossy()): { "lastStartTime": 9_000 },
                "work/relative": { "lastStartTime": 8_000 },
                (kept.to_string_lossy()): { "lastStartTime": 1_000 },
            } })
            .to_string(),
        );

        assert_eq!(profile_projects(&world.paths.default_profile()), [kept]);
    }

    #[test]
    fn a_profile_without_a_readable_claude_json_has_no_projects() {
        let world = World::new();
        let profile = world.paths.default_profile();
        assert_eq!(profile_projects(&profile), Vec::<PathBuf>::new());

        for text in ["{ not json", "[]", "{}", r#"{"projects":["a"]}"#] {
            world.write_global_config(text);

            assert_eq!(profile_projects(&profile), Vec::<PathBuf>::new(), "{text}");
        }
    }

    #[test]
    fn known_projects_list_the_recents_first_then_the_profiles_each_once() {
        let world = World::new();
        let recent_a = world.folder("work/recent-a");
        let gone = world.missing("work/gone");
        let shared = world.folder("work/shared");
        let profile_only = world.folder("work/profile-only");

        let known = known_projects(
            &[recent_a.clone(), gone, shared.clone(), recent_a.clone()],
            &[profile_only.clone(), shared.clone()],
        );

        assert_eq!(known, [recent_a, shared, profile_only]);
    }

    #[test]
    fn recent_projects_continue_with_the_projects_the_profile_ran_claude_code_in() {
        let world = World::new();
        let recent_project = world.folder("work/recent");
        let harbor = world.folder("work/harbor");
        world.write_global_config(
            &json!({ "projects": {
                (recent_project.to_string_lossy()): { "lastStartTime": 5_000 },
                (harbor.to_string_lossy()): { "lastStartTime": 1_000 },
            } })
            .to_string(),
        );

        let listed = recent_projects(
            &world.paths,
            &recent(&[&recent_project]),
            &world.paths.default_profile(),
        );

        assert_eq!(
            listed
                .iter()
                .map(|project| (project.name.as_str(), project.display_path.as_str()))
                .collect::<Vec<_>>(),
            [("recent", "~/work/recent"), ("harbor", "~/work/harbor")]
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
