//! `recent-items.json`: the items opened last in each environment (profile + project), most recent first, so Go
//! To lists them first. Entries without an absolute profile path, blank ids, environments left without items,
//! repeats and entries beyond the limits are dropped on load and on every change (ADR 0013).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::json_store::JsonStore;
use super::lenient::{lenient, lenient_list};
use crate::error::{AppError, AppResult};

const RECENT_ITEMS_FILE: &str = "recent-items.json";
/// Items kept per environment.
const MAX_ITEMS: usize = 20;
/// Environments kept.
const MAX_ENVIRONMENTS: usize = 20;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RecentItems {
    /// The environment used last goes first; the one used longest ago is dropped first when the list is full.
    #[serde(deserialize_with = "lenient_list")]
    pub environments: Vec<EnvironmentItems>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EnvironmentItems {
    pub profile: PathBuf,
    #[serde(deserialize_with = "lenient")]
    pub project: Option<PathBuf>,
    /// Item ids, the one opened last first.
    #[serde(deserialize_with = "lenient_list")]
    pub items: Vec<String>,
}

impl EnvironmentItems {
    fn is(&self, profile: &Path, project: Option<&Path>) -> bool {
        self.profile == profile && self.project.as_deref() == project
    }
}

impl RecentItems {
    pub fn repaired(self) -> Self {
        let mut kept: Vec<EnvironmentItems> = Vec::new();
        for mut environment in self.environments {
            let valid = environment.profile.is_absolute()
                && environment.project.as_ref().is_none_or(|p| p.is_absolute());
            if !valid
                || kept
                    .iter()
                    .any(|other| other.is(&environment.profile, environment.project.as_deref()))
            {
                continue;
            }
            environment.items = repaired_items(environment.items);
            if !environment.items.is_empty() {
                kept.push(environment);
            }
        }
        kept.truncate(MAX_ENVIRONMENTS);
        Self { environments: kept }
    }

    /// The items opened last in the environment, most recent first.
    pub fn items(&self, profile: &Path, project: Option<&Path>) -> &[String] {
        self.environments
            .iter()
            .find(|environment| environment.is(profile, project))
            .map(|environment| environment.items.as_slice())
            .unwrap_or(&[])
    }
}

fn repaired_items(items: Vec<String>) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for item in items {
        if !is_blank(&item) && !kept.contains(&item) {
            kept.push(item);
        }
    }
    kept.truncate(MAX_ITEMS);
    kept
}

fn is_blank(item: &str) -> bool {
    item.trim().is_empty()
}

pub struct RecentItemsStore {
    store: JsonStore<RecentItems>,
}

impl RecentItemsStore {
    pub fn open(dir: &Path) -> Self {
        Self {
            store: JsonStore::open_with(dir.join(RECENT_ITEMS_FILE), RecentItems::repaired),
        }
    }

    pub fn get(&self) -> RecentItems {
        self.store.read(RecentItems::clone)
    }

    /// Puts `item` first in the environment's list and the environment first; whether anything changed. A blank
    /// id stores nothing.
    pub fn touch(&self, profile: &Path, project: Option<&Path>, item: &str) -> AppResult<bool> {
        if is_blank(item) {
            return Ok(false);
        }
        self.store
            .update(|recent| {
                let before = recent.clone();
                let at = recent
                    .environments
                    .iter()
                    .position(|environment| environment.is(profile, project));
                let mut environment = match at {
                    Some(at) => recent.environments.remove(at),
                    None => EnvironmentItems {
                        profile: profile.to_path_buf(),
                        project: project.map(Path::to_path_buf),
                        items: Vec::new(),
                    },
                };
                environment.items.retain(|id| id != item);
                environment.items.insert(0, item.to_string());
                recent.environments.insert(0, environment);
                *recent = std::mem::take(recent).repaired();
                *recent != before
            })
            .map_err(AppError::from)
    }

    /// Drops the items of every environment in `profile`, once it is taken off the list; whether any were kept.
    pub fn forget_profile(&self, profile: &Path) -> AppResult<bool> {
        self.store
            .update(|recent| {
                let before = recent.environments.len();
                recent
                    .environments
                    .retain(|environment| environment.profile != profile);
                recent.environments.len() != before
            })
            .map_err(AppError::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use std::fs;

    const PROFILE: &str = "/demo/profile";
    const PROJECT: &str = "/demo/projects/app";

    fn profile() -> &'static Path {
        Path::new(PROFILE)
    }

    fn project() -> Option<&'static Path> {
        Some(Path::new(PROJECT))
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn environment(profile: &str, project: Option<&str>, items: &[&str]) -> EnvironmentItems {
        EnvironmentItems {
            profile: PathBuf::from(profile),
            project: project.map(PathBuf::from),
            items: strings(items),
        }
    }

    fn numbered(prefix: &str, count: usize) -> Vec<String> {
        (0..count).map(|i| format!("{prefix}-{i}")).collect()
    }

    #[test]
    fn a_new_store_has_no_items_for_any_environment() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());

        assert_eq!(store.get(), RecentItems::default());
        assert_eq!(store.get().items(profile(), None), &[] as &[String]);
    }

    #[test]
    fn touching_puts_the_item_first_and_reports_the_change() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());

        assert_eq!(store.touch(profile(), project(), "a"), Ok(true));
        assert_eq!(store.touch(profile(), project(), "b"), Ok(true));
        assert_eq!(store.touch(profile(), project(), "a"), Ok(true));

        assert_eq!(
            store.get().items(profile(), project()),
            strings(&["a", "b"])
        );
    }

    #[test]
    fn forgetting_a_profile_drops_its_environments_and_keeps_the_others() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        let other = Path::new("/demo/other-profile");
        store.touch(profile(), project(), "a").unwrap();
        store.touch(profile(), None, "b").unwrap();
        store.touch(other, project(), "c").unwrap();

        assert_eq!(store.forget_profile(profile()), Ok(true));
        assert_eq!(store.forget_profile(profile()), Ok(false));

        assert_eq!(store.get().items(profile(), project()), &[] as &[String]);
        assert_eq!(store.get().items(profile(), None), &[] as &[String]);
        assert_eq!(store.get().items(other, project()), strings(&["c"]));
        assert_eq!(
            RecentItemsStore::open(dir.path())
                .get()
                .items(other, project()),
            strings(&["c"])
        );
    }

    #[test]
    fn touching_the_first_item_of_the_first_environment_again_changes_nothing() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        store.touch(profile(), project(), "a").unwrap();

        assert_eq!(store.touch(profile(), project(), "a"), Ok(false));
    }

    #[test]
    fn environments_are_kept_apart_by_project() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        store.touch(profile(), None, "a").unwrap();
        store.touch(profile(), project(), "b").unwrap();

        let recent = store.get();

        assert_eq!(recent.items(profile(), None), strings(&["a"]));
        assert_eq!(recent.items(profile(), project()), strings(&["b"]));
        assert_eq!(
            recent.items(Path::new("/demo/other"), None),
            &[] as &[String]
        );
    }

    #[test]
    fn touching_moves_the_environment_first() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        store.touch(profile(), None, "a").unwrap();
        store.touch(profile(), project(), "b").unwrap();
        store.touch(profile(), None, "c").unwrap();

        assert_eq!(
            store.get().environments,
            vec![
                environment(PROFILE, None, &["c", "a"]),
                environment(PROFILE, Some(PROJECT), &["b"]),
            ]
        );
    }

    #[test]
    fn touching_beyond_the_item_cap_drops_the_oldest() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        for id in numbered("item", MAX_ITEMS + 1) {
            store.touch(profile(), None, &id).unwrap();
        }

        let recent = store.get();
        let items = recent.items(profile(), None);
        assert_eq!(items.len(), MAX_ITEMS);
        assert_eq!(items[0], format!("item-{MAX_ITEMS}"));
        assert!(!items.contains(&"item-0".to_string()));
    }

    #[test]
    fn touching_beyond_the_environment_cap_drops_the_one_used_longest_ago() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        for i in 0..=MAX_ENVIRONMENTS {
            let profile = PathBuf::from(format!("/demo/profile-{i}"));
            store.touch(&profile, None, "a").unwrap();
        }

        let recent = store.get();
        assert_eq!(recent.environments.len(), MAX_ENVIRONMENTS);
        assert_eq!(
            recent.environments[0].profile,
            PathBuf::from(format!("/demo/profile-{MAX_ENVIRONMENTS}"))
        );
        assert_eq!(
            recent.items(Path::new("/demo/profile-0"), None),
            &[] as &[String]
        );
    }

    #[test]
    fn touching_in_a_relative_profile_stores_nothing() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());

        assert_eq!(store.touch(Path::new("demo/profile"), None, "a"), Ok(false));
        assert_eq!(store.get(), RecentItems::default());
    }

    #[test]
    fn repair_drops_relative_paths_repeated_environments_empty_ids_and_repeats() {
        let recent = RecentItems {
            environments: vec![
                environment(PROFILE, None, &["a", "", " ", "b", "a"]),
                environment("relative/profile", None, &["x"]),
                environment(PROFILE, Some("relative/project"), &["x"]),
                environment(PROFILE, None, &["later"]),
                environment(PROFILE, Some(PROJECT), &["c"]),
            ],
        };

        assert_eq!(
            recent.repaired().environments,
            vec![
                environment(PROFILE, None, &["a", "b"]),
                environment(PROFILE, Some(PROJECT), &["c"]),
            ]
        );
    }

    #[test]
    fn a_file_with_bad_fields_loads_repaired() {
        let dir = temp_config_dir();
        fs::write(
            dir.path().join("recent-items.json"),
            r#"{"environments":[
                {"profile":"/demo/profile","project":5,"items":["a",3,"a","b",null]},
                "junk",
                {"profile":"/demo/p2","project":"/demo/projects/app","items":"nope"}
            ]}"#,
        )
        .unwrap();

        assert_eq!(
            RecentItemsStore::open(dir.path()).get().environments,
            vec![environment(PROFILE, None, &["a", "b"])]
        );
    }

    #[test]
    fn touching_a_blank_id_changes_nothing() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        store.touch(profile(), None, "a").unwrap();
        store.touch(profile(), project(), "b").unwrap();
        let before = store.get();

        for id in ["", "  "] {
            assert_eq!(store.touch(profile(), None, id), Ok(false), "{id:?}");
            assert_eq!(
                store.touch(Path::new("/demo/new"), None, id),
                Ok(false),
                "{id:?}"
            );
        }

        assert_eq!(store.get(), before);
    }

    #[test]
    fn repair_drops_environments_left_without_items() {
        let recent = RecentItems {
            environments: vec![
                environment(PROFILE, None, &["", "  ", "\t"]),
                environment("/demo/p2", None, &[]),
                environment("/demo/p3", None, &["a", "a", " "]),
            ],
        };

        assert_eq!(
            recent.repaired().environments,
            vec![environment("/demo/p3", None, &["a"])]
        );
    }

    #[test]
    fn items_survive_a_reopen() {
        let dir = temp_config_dir();
        let store = RecentItemsStore::open(dir.path());
        store.touch(profile(), None, "a").unwrap();
        store.touch(profile(), project(), "b").unwrap();

        assert_eq!(RecentItemsStore::open(dir.path()).get(), store.get());
    }

    #[test]
    fn recent_items_serialize_with_camel_case_fields() {
        assert_eq!(
            serde_json::to_value(RecentItems {
                environments: vec![environment(PROFILE, Some(PROJECT), &["a"])],
            })
            .unwrap(),
            serde_json::json!({
                "environments": [{ "profile": PROFILE, "project": PROJECT, "items": ["a"] }]
            })
        );
    }
}
