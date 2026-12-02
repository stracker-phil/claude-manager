//! `recents.json`: the projects and profiles opened last, most recent first. Entries that are no absolute path,
//! repeats and entries beyond `MAX_RECENTS` are dropped on load and on every change (ADR 0013).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::json_store::JsonStore;
use super::lenient::lenient_list;
use crate::error::{AppError, AppResult};

const RECENTS_FILE: &str = "recents.json";
pub const MAX_RECENTS: usize = 10;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Recents {
    #[serde(deserialize_with = "lenient_list")]
    pub projects: Vec<PathBuf>,
    /// Profile folders (`CLAUDE_CONFIG_DIR`) other than the default one.
    #[serde(deserialize_with = "lenient_list")]
    pub profiles: Vec<PathBuf>,
}

impl Recents {
    pub fn repaired(self) -> Self {
        Self {
            projects: repaired_list(self.projects),
            profiles: repaired_list(self.profiles),
        }
    }
}

fn repaired_list(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut kept: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_absolute() && !kept.contains(&path) {
            kept.push(path);
        }
    }
    kept.truncate(MAX_RECENTS);
    kept
}

/// Moves `path` to the front of `list`.
fn touch(list: &mut Vec<PathBuf>, path: &Path) {
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(MAX_RECENTS);
}

fn absolute(path: &Path) -> AppResult<&Path> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(AppError::Invalid(format!(
            "{} is not an absolute path",
            path.display()
        )))
    }
}

pub struct RecentsStore {
    store: JsonStore<Recents>,
}

impl RecentsStore {
    pub fn open(dir: &Path) -> Self {
        Self {
            store: JsonStore::open_with(dir.join(RECENTS_FILE), Recents::repaired),
        }
    }

    pub fn get(&self) -> Recents {
        self.store.read(Recents::clone)
    }

    /// Puts `project` first; whether the list changed.
    pub fn touch_project(&self, project: &Path) -> AppResult<bool> {
        let project = absolute(project)?;
        self.edit(|recents| touch(&mut recents.projects, project))
    }

    pub fn touch_profile(&self, profile: &Path) -> AppResult<bool> {
        let profile = absolute(profile)?;
        self.edit(|recents| touch(&mut recents.profiles, profile))
    }

    pub fn forget_project(&self, project: &Path) -> AppResult<bool> {
        self.edit(|recents| recents.projects.retain(|p| p != project))
    }

    pub fn forget_profile(&self, profile: &Path) -> AppResult<bool> {
        self.edit(|recents| recents.profiles.retain(|p| p != profile))
    }

    /// Replaces everything (the demo seed).
    pub fn replace(&self, recents: Recents) -> AppResult<bool> {
        self.edit(|current| *current = recents)
    }

    fn edit(&self, edit: impl FnOnce(&mut Recents)) -> AppResult<bool> {
        self.store
            .update(|recents| {
                let before = recents.clone();
                edit(recents);
                *recents = std::mem::take(recents).repaired();
                *recents != before
            })
            .map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;
    use std::fs;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    fn numbered(count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|i| PathBuf::from(format!("/demo/project-{i}")))
            .collect()
    }

    #[test]
    fn repair_drops_relative_paths_and_repeats_keeping_the_first() {
        let recents = Recents {
            projects: paths(&["/demo/a", "relative/b", "/demo/c", "/demo/a", "./d"]),
            profiles: paths(&["/demo/p", "/demo/p", "p2"]),
        };

        assert_eq!(
            recents.repaired(),
            Recents {
                projects: paths(&["/demo/a", "/demo/c"]),
                profiles: paths(&["/demo/p"]),
            }
        );
    }

    #[test]
    fn repair_keeps_the_ten_most_recent_entries() {
        let recents = Recents {
            projects: numbered(MAX_RECENTS + 3),
            profiles: Vec::new(),
        };

        assert_eq!(recents.repaired().projects, numbered(MAX_RECENTS));
    }

    #[test]
    fn a_file_with_bad_entries_loads_repaired() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("recents.json"),
            r#"{"projects":["/demo/a",5,"rel",null,"/demo/a","/demo/b"],"profiles":"nope"}"#,
        )
        .unwrap();

        assert_eq!(
            RecentsStore::open(dir.path()).get(),
            Recents {
                projects: paths(&["/demo/a", "/demo/b"]),
                profiles: Vec::new(),
            }
        );
    }

    #[test]
    fn a_new_store_has_no_recents() {
        let dir = temp_config_dir();
        assert_eq!(RecentsStore::open(dir.path()).get(), Recents::default());
    }

    #[test]
    fn touching_a_project_moves_it_to_the_front_and_reports_the_change() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());

        assert_eq!(store.touch_project(Path::new("/demo/a")), Ok(true));
        assert_eq!(store.touch_project(Path::new("/demo/b")), Ok(true));
        assert_eq!(store.touch_project(Path::new("/demo/a")), Ok(true));

        assert_eq!(store.get().projects, paths(&["/demo/a", "/demo/b"]));
    }

    #[test]
    fn touching_the_first_project_again_changes_nothing() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/a")).unwrap();

        assert_eq!(store.touch_project(Path::new("/demo/a")), Ok(false));
    }

    #[test]
    fn touching_a_profile_keeps_projects_apart() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/a")).unwrap();

        assert_eq!(store.touch_profile(Path::new("/demo/profile")), Ok(true));
        assert_eq!(store.touch_profile(Path::new("/demo/profile")), Ok(false));

        assert_eq!(
            store.get(),
            Recents {
                projects: paths(&["/demo/a"]),
                profiles: paths(&["/demo/profile"]),
            }
        );
    }

    #[test]
    fn touching_beyond_the_cap_drops_the_oldest() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        for path in numbered(MAX_RECENTS + 1) {
            store.touch_project(&path).unwrap();
        }

        let projects = store.get().projects;
        assert_eq!(projects.len(), MAX_RECENTS);
        assert_eq!(projects[0], PathBuf::from("/demo/project-10"));
        assert!(!projects.contains(&PathBuf::from("/demo/project-0")));
    }

    #[test]
    fn a_relative_path_is_invalid_and_changes_nothing() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());

        for result in [
            store.touch_project(Path::new("demo/a")),
            store.touch_profile(Path::new("demo/a")),
        ] {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::Invalid);
        }
        assert_eq!(store.get(), Recents::default());
    }

    #[test]
    fn forgetting_a_project_removes_it_and_reports_the_change() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/a")).unwrap();
        store.touch_project(Path::new("/demo/b")).unwrap();

        assert_eq!(store.forget_project(Path::new("/demo/a")), Ok(true));
        assert_eq!(store.forget_project(Path::new("/demo/a")), Ok(false));

        assert_eq!(store.get().projects, paths(&["/demo/b"]));
    }

    #[test]
    fn forgetting_a_profile_removes_it_and_leaves_the_projects() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/a")).unwrap();
        store.touch_profile(Path::new("/demo/p1")).unwrap();
        store.touch_profile(Path::new("/demo/p2")).unwrap();

        assert_eq!(store.forget_profile(Path::new("/demo/p1")), Ok(true));
        assert_eq!(store.forget_profile(Path::new("/demo/p1")), Ok(false));

        assert_eq!(
            store.get(),
            Recents {
                projects: paths(&["/demo/a"]),
                profiles: paths(&["/demo/p2"]),
            }
        );
    }

    #[test]
    fn replace_swaps_everything_after_repairing_it() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/old")).unwrap();
        let next = Recents {
            projects: paths(&["/demo/a", "rel"]),
            profiles: paths(&["/demo/p"]),
        };

        assert_eq!(store.replace(next.clone()), Ok(true));
        assert_eq!(store.replace(next), Ok(false));

        assert_eq!(
            store.get(),
            Recents {
                projects: paths(&["/demo/a"]),
                profiles: paths(&["/demo/p"]),
            }
        );
    }

    #[test]
    fn recents_survive_a_reopen() {
        let dir = temp_config_dir();
        let store = RecentsStore::open(dir.path());
        store.touch_project(Path::new("/demo/a")).unwrap();
        store.touch_project(Path::new("/demo/b")).unwrap();
        store.touch_profile(Path::new("/demo/profile")).unwrap();

        assert_eq!(RecentsStore::open(dir.path()).get(), store.get());
    }

    #[test]
    fn recents_serialize_with_camel_case_fields() {
        assert_eq!(
            serde_json::to_value(Recents {
                projects: paths(&["/demo/a"]),
                profiles: paths(&["/demo/p"]),
            })
            .unwrap(),
            serde_json::json!({ "projects": ["/demo/a"], "profiles": ["/demo/p"] })
        );
    }
}
