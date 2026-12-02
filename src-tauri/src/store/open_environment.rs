//! `environment.json`: the profile and project open when the app last changed them, reopened on the next start.
//! A path that is not absolute loads as none (ADR 0013).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::json_store::JsonStore;
use super::lenient::lenient;
use crate::error::{AppError, AppResult};

const OPEN_ENVIRONMENT_FILE: &str = "environment.json";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OpenEnvironment {
    /// The profile folder; `None` until the owner first opens an environment.
    #[serde(deserialize_with = "lenient")]
    pub profile: Option<PathBuf>,
    /// The project folder; `None` is no project.
    #[serde(deserialize_with = "lenient")]
    pub project: Option<PathBuf>,
}

impl OpenEnvironment {
    pub fn repaired(self) -> Self {
        Self {
            profile: self.profile.filter(|p| p.is_absolute()),
            project: self.project.filter(|p| p.is_absolute()),
        }
    }
}

pub struct OpenEnvironmentStore {
    store: JsonStore<OpenEnvironment>,
}

impl OpenEnvironmentStore {
    pub fn open(dir: &Path) -> Self {
        Self {
            store: JsonStore::open_with(dir.join(OPEN_ENVIRONMENT_FILE), OpenEnvironment::repaired),
        }
    }

    pub fn get(&self) -> OpenEnvironment {
        self.store.read(OpenEnvironment::clone)
    }

    /// Remembers `profile` with `project`; whether that changed anything. Relative paths are invalid.
    pub fn set(&self, profile: &Path, project: Option<&Path>) -> AppResult<bool> {
        for path in std::iter::once(profile).chain(project) {
            if !path.is_absolute() {
                return Err(AppError::Invalid(format!(
                    "{} is not an absolute path",
                    path.display()
                )));
            }
        }
        let next = OpenEnvironment {
            profile: Some(profile.to_path_buf()),
            project: project.map(Path::to_path_buf),
        };
        self.store
            .update(|open| {
                let changed = *open != next;
                *open = next;
                changed
            })
            .map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    fn open(profile: &str, project: Option<&str>) -> OpenEnvironment {
        OpenEnvironment {
            profile: Some(PathBuf::from(profile)),
            project: project.map(PathBuf::from),
        }
    }

    #[test]
    fn nothing_is_open_before_the_first_environment_is_chosen() {
        let dir = temp_config_dir();

        assert_eq!(
            OpenEnvironmentStore::open(dir.path()).get(),
            OpenEnvironment::default()
        );
    }

    #[test]
    fn setting_the_environment_reports_whether_it_changed() {
        let dir = temp_config_dir();
        let store = OpenEnvironmentStore::open(dir.path());

        assert_eq!(
            store.set(Path::new("/demo/profile"), Some(Path::new("/demo/app"))),
            Ok(true)
        );
        assert_eq!(
            store.set(Path::new("/demo/profile"), Some(Path::new("/demo/app"))),
            Ok(false)
        );
        assert_eq!(store.get(), open("/demo/profile", Some("/demo/app")));
    }

    #[test]
    fn setting_no_project_clears_the_remembered_one() {
        let dir = temp_config_dir();
        let store = OpenEnvironmentStore::open(dir.path());
        store
            .set(Path::new("/demo/profile"), Some(Path::new("/demo/app")))
            .unwrap();

        assert_eq!(store.set(Path::new("/demo/profile"), None), Ok(true));

        assert_eq!(store.get(), open("/demo/profile", None));
    }

    #[test]
    fn a_relative_path_is_invalid_and_leaves_the_environment_as_it_was() {
        let dir = temp_config_dir();
        let store = OpenEnvironmentStore::open(dir.path());
        store
            .set(Path::new("/demo/profile"), Some(Path::new("/demo/app")))
            .unwrap();

        for (profile, project) in [
            ("relative/profile", Some("/demo/other")),
            ("/demo/other", Some("relative/app")),
        ] {
            let err = store
                .set(Path::new(profile), project.map(Path::new))
                .unwrap_err();
            assert_eq!(err.kind(), ErrorKind::Invalid, "{profile} {project:?}");
        }
        assert_eq!(store.get(), open("/demo/profile", Some("/demo/app")));
    }

    #[test]
    fn the_open_environment_survives_a_reopen() {
        let dir = temp_config_dir();
        OpenEnvironmentStore::open(dir.path())
            .set(Path::new("/demo/profile"), Some(Path::new("/demo/app")))
            .unwrap();

        assert_eq!(
            OpenEnvironmentStore::open(dir.path()).get(),
            open("/demo/profile", Some("/demo/app"))
        );
    }

    #[test]
    fn the_file_holds_camel_case_paths() {
        let dir = temp_config_dir();
        OpenEnvironmentStore::open(dir.path())
            .set(Path::new("/demo/profile"), None)
            .unwrap();

        let saved: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.path().join("environment.json")).unwrap())
                .unwrap();
        assert_eq!(
            saved,
            serde_json::json!({ "profile": "/demo/profile", "project": null })
        );
    }

    #[test]
    fn relative_paths_in_the_file_load_as_none() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("environment.json"),
            r#"{"profile":"relative/profile","project":"relative/app"}"#,
        )
        .unwrap();

        assert_eq!(
            OpenEnvironmentStore::open(dir.path()).get(),
            OpenEnvironment::default()
        );
    }

    #[test]
    fn a_valid_path_stays_when_the_other_one_is_relative() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("environment.json"),
            r#"{"profile":"/demo/profile","project":"relative/app"}"#,
        )
        .unwrap();

        assert_eq!(
            OpenEnvironmentStore::open(dir.path()).get(),
            open("/demo/profile", None)
        );
    }

    #[test]
    fn fields_of_the_wrong_shape_load_as_none_and_the_file_stays() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("environment.json"),
            r#"{"profile":5,"project":"/demo/app"}"#,
        )
        .unwrap();

        assert_eq!(
            OpenEnvironmentStore::open(dir.path()).get(),
            open_project_only("/demo/app")
        );
        assert!(dir.path().join("environment.json").exists());
    }

    fn open_project_only(project: &str) -> OpenEnvironment {
        OpenEnvironment {
            profile: None,
            project: Some(PathBuf::from(project)),
        }
    }
}
