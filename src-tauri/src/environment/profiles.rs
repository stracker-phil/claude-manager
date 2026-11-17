//! Profile discovery: the Default profile (`~/.claude`), sibling `~/.claude-<name>` folders that look like
//! profiles, the launching environment's `CLAUDE_CONFIG_DIR`, the folders added in Settings → Profiles and the
//! ones the owner opened before (`recents.json`).

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::claude_paths::{ClaudePaths, Profile};
use crate::error::{AppError, AppResult};

/// A folder is a profile when it holds one of these.
const PROFILE_MARKERS: &[&str] = &["settings.json", "CLAUDE.md", "projects", "plugins"];
const SIBLING_PREFIXES: &[&str] = &[".claude-", ".claude_"];
const DEFAULT_NAME: &str = "Default";

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    /// The config folder; `CLAUDE_CONFIG_DIR` unless it is the default.
    pub path: PathBuf,
    /// `Default`, `Work`.
    pub name: String,
    /// `~/.claude-work`.
    pub display_path: String,
    pub is_default: bool,
}

impl ProfileInfo {
    pub fn new(paths: &ClaudePaths, profile: &Profile) -> Self {
        Self {
            path: profile.dir().to_path_buf(),
            name: profile_name(profile),
            display_path: tildify(paths.home(), profile.dir()),
            is_default: profile.is_default(),
        }
    }
}

/// `Default` for `~/.claude`; else the folder name without its leading dot and `claude-`, capitalized.
fn profile_name(profile: &Profile) -> String {
    if profile.is_default() {
        return DEFAULT_NAME.into();
    }
    let folder = profile
        .dir()
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let short = SIBLING_PREFIXES
        .iter()
        .find_map(|prefix| folder.strip_prefix(prefix))
        .filter(|rest| !rest.is_empty())
        .unwrap_or_else(|| folder.trim_start_matches('.'));
    let mut chars = short.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `path` with the home folder written as `~`.
pub fn tildify(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Every profile: the Default one first (even before Claude Code created it), then siblings by name, then the
/// `added` folders that still exist.
pub fn discover(paths: &ClaudePaths, added: &[PathBuf]) -> Vec<Profile> {
    let mut found = vec![paths.default_profile()];
    let mut siblings: Vec<PathBuf> = fs::read_dir(paths.home())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            SIBLING_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        .map(|entry| entry.path())
        .filter(|dir| looks_like_profile(dir))
        .collect();
    siblings.sort();
    for dir in siblings
        .into_iter()
        .chain(added.iter().filter(|dir| dir.is_dir()).cloned())
    {
        if found.iter().all(|profile| profile.dir() != dir) {
            found.push(paths.profile(&dir));
        }
    }
    found
}

/// Where profiles come from besides the Default one and its siblings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileSources {
    /// `CLAUDE_CONFIG_DIR` of the environment the app was started in.
    pub environment: Option<PathBuf>,
    /// Added in Settings → Profiles (`extraProfileDirs`).
    pub added: Vec<PathBuf>,
    /// Opened before (`recents.json`).
    pub recent: Vec<PathBuf>,
}

impl ProfileSources {
    /// The profiles from the default folder, siblings and these sources.
    pub fn discover(&self, paths: &ClaudePaths) -> Vec<Profile> {
        let extra: Vec<PathBuf> = self
            .environment
            .iter()
            .chain(&self.added)
            .chain(&self.recent)
            .cloned()
            .collect();
        discover(paths, &extra)
    }

    /// Every profile as Settings → Profiles lists it: where it was found, and whether Remove takes it off.
    pub fn entries(&self, paths: &ClaudePaths) -> Vec<ProfileEntry> {
        self.discover(paths)
            .iter()
            .map(|profile| {
                let dir = profile.dir();
                let added = self.added.iter().any(|added| added == dir);
                let origin = if profile.is_default() {
                    ProfileOrigin::Default
                } else if is_sibling(paths, dir) {
                    ProfileOrigin::Sibling
                } else if self.environment.as_deref() == Some(dir) {
                    ProfileOrigin::Environment
                } else if added {
                    ProfileOrigin::Added
                } else {
                    ProfileOrigin::Recent
                };
                let removable = added || origin == ProfileOrigin::Recent;
                ProfileEntry {
                    profile: ProfileInfo::new(paths, profile),
                    note: origin.note().into(),
                    origin,
                    removable,
                }
            })
            .collect()
    }
}

/// Where a profile was found.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ProfileOrigin {
    Default,
    Sibling,
    Environment,
    Added,
    Recent,
}

impl ProfileOrigin {
    fn note(self) -> &'static str {
        match self {
            Self::Default => "Claude Code's own folder",
            Self::Sibling => "Found next to ~/.claude",
            Self::Environment => "From CLAUDE_CONFIG_DIR",
            Self::Added => "Added here",
            Self::Recent => "Opened before",
        }
    }
}

/// A profile on Settings → Profiles.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ProfileEntry {
    pub profile: ProfileInfo,
    pub origin: ProfileOrigin,
    /// The label shown after the path on Settings → Profiles.
    pub note: String,
    /// Added in Settings or opened before, so Remove takes it off the list.
    pub removable: bool,
}

/// `dir` as a profile folder to add: an absolute folder that isn't listed yet (`known`).
pub fn checked_new_profile(
    paths: &ClaudePaths,
    known: &[Profile],
    dir: &Path,
) -> AppResult<PathBuf> {
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(AppError::NotFound(format!(
            "No folder at {}",
            tildify(paths.home(), dir)
        )));
    }
    if known.iter().any(|profile| profile.dir() == dir) {
        return Err(AppError::Invalid(format!(
            "{} is already listed",
            tildify(paths.home(), dir)
        )));
    }
    Ok(dir.to_path_buf())
}

fn is_sibling(paths: &ClaudePaths, dir: &Path) -> bool {
    dir.parent() == Some(paths.home())
        && dir.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            SIBLING_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
        })
        && looks_like_profile(dir)
}

fn looks_like_profile(dir: &Path) -> bool {
    dir.is_dir()
        && PROFILE_MARKERS
            .iter()
            .any(|marker| dir.join(marker).exists())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    fn world() -> (tempfile::TempDir, ClaudePaths) {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        (dir, paths)
    }

    fn make_dir(path: &Path) -> PathBuf {
        fs::create_dir_all(path).unwrap();
        path.to_path_buf()
    }

    fn make_profile(paths: &ClaudePaths, folder: &str, marker: &str) -> PathBuf {
        let dir = make_dir(&paths.home().join(folder));
        if marker.ends_with(".json") || marker.ends_with(".md") {
            fs::write(dir.join(marker), "{}").unwrap();
        } else {
            make_dir(&dir.join(marker));
        }
        dir
    }

    fn dirs(profiles: &[Profile]) -> Vec<PathBuf> {
        profiles
            .iter()
            .map(|profile| profile.dir().to_path_buf())
            .collect()
    }

    #[test]
    fn the_default_profile_is_listed_first_even_before_claude_code_created_it() {
        let (_dir, paths) = world();

        let found = discover(&paths, &[]);

        assert_eq!(dirs(&found), [paths.home().join(".claude")]);
        assert!(found[0].is_default());
    }

    #[test]
    fn sibling_folders_with_a_profile_marker_follow_the_default_sorted_by_name() {
        let (_dir, paths) = world();
        let default = make_profile(&paths, ".claude", "settings.json");
        let zeta = make_profile(&paths, ".claude-zeta", "CLAUDE.md");
        let work = make_profile(&paths, ".claude-work", "settings.json");
        let play = make_profile(&paths, ".claude_play", "projects");
        let plugins = make_profile(&paths, ".claude-alpha", "plugins");

        let found = discover(&paths, &[]);

        assert_eq!(dirs(&found), [default, plugins, work, zeta, play]);
    }

    #[test]
    fn siblings_without_a_marker_other_prefixes_and_plain_files_are_not_profiles() {
        let (_dir, paths) = world();
        make_dir(&paths.home().join(".claude-empty"));
        make_profile(&paths, ".clauderc", "settings.json");
        make_profile(&paths, "claude-work", "settings.json");
        make_profile(&paths, "work", "settings.json");
        fs::write(paths.home().join(".claude-file"), "x").unwrap();
        fs::write(paths.home().join(".claude.json"), "{}").unwrap();

        assert_eq!(dirs(&discover(&paths, &[])), [paths.home().join(".claude")]);
    }

    #[test]
    fn added_profiles_follow_the_siblings_when_they_exist() {
        let (dir, paths) = world();
        let work = make_profile(&paths, ".claude-work", "settings.json");
        let team = make_dir(&dir.path().join("elsewhere/team-profile"));
        let missing = dir.path().join("elsewhere/gone");

        let found = discover(&paths, &[team.clone(), missing, work.clone()]);

        assert_eq!(dirs(&found), [paths.home().join(".claude"), work, team]);
    }

    #[test]
    fn a_profile_is_listed_once_however_it_is_found_or_added() {
        let (dir, paths) = world();
        let default = make_dir(&paths.home().join(".claude"));
        let work = make_profile(&paths, ".claude-work", "settings.json");
        let team = make_dir(&dir.path().join("team"));

        let found = discover(
            &paths,
            &[default.clone(), work.clone(), team.clone(), team.clone()],
        );

        assert_eq!(dirs(&found), [default, work, team]);
    }

    #[test]
    fn profile_sources_list_the_environment_then_added_then_recent_folders_once() {
        let (dir, paths) = world();
        let from_env = make_dir(&dir.path().join("elsewhere/from-env"));
        let added = make_dir(&dir.path().join("elsewhere/added"));
        let recent = make_dir(&dir.path().join("elsewhere/recent"));
        let sources = ProfileSources {
            environment: Some(from_env.clone()),
            added: vec![added.clone(), from_env.clone()],
            recent: vec![recent.clone(), added.clone()],
        };

        let found = sources.discover(&paths);

        assert_eq!(
            dirs(&found),
            [paths.home().join(".claude"), from_env, added, recent]
        );
    }

    #[test]
    fn profile_sources_without_anything_find_only_the_default_profile() {
        let (_dir, paths) = world();

        let found = ProfileSources::default().discover(&paths);

        assert_eq!(dirs(&found), [paths.home().join(".claude")]);
    }

    #[test]
    fn entries_say_where_each_profile_came_from_and_which_can_be_removed() {
        let (dir, paths) = world();
        let work = make_profile(&paths, ".claude-work", "settings.json");
        let from_env = make_dir(&dir.path().join("elsewhere/from-env"));
        let added = make_dir(&dir.path().join("elsewhere/added"));
        let recent = make_dir(&dir.path().join("elsewhere/recent"));
        let sources = ProfileSources {
            environment: Some(from_env.clone()),
            added: vec![added.clone()],
            recent: vec![recent.clone()],
        };

        let entries = sources.entries(&paths);

        assert_eq!(
            entries
                .iter()
                .map(|entry| (
                    entry.profile.path.clone(),
                    entry.origin,
                    entry.note.as_str(),
                    entry.removable
                ))
                .collect::<Vec<_>>(),
            [
                (
                    paths.home().join(".claude"),
                    ProfileOrigin::Default,
                    "Claude Code's own folder",
                    false
                ),
                (
                    work,
                    ProfileOrigin::Sibling,
                    "Found next to ~/.claude",
                    false
                ),
                (
                    from_env,
                    ProfileOrigin::Environment,
                    "From CLAUDE_CONFIG_DIR",
                    false
                ),
                (added, ProfileOrigin::Added, "Added here", true),
                (recent, ProfileOrigin::Recent, "Opened before", true),
            ]
        );
    }

    #[test]
    fn a_sibling_that_was_also_added_is_a_sibling_and_removable() {
        let (_dir, paths) = world();
        let work = make_profile(&paths, ".claude-work", "settings.json");
        let sources = ProfileSources {
            added: vec![work.clone()],
            ..ProfileSources::default()
        };

        let entries = sources.entries(&paths);

        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].profile.path, work);
        assert_eq!(entries[1].origin, ProfileOrigin::Sibling);
        assert!(entries[1].removable);
    }

    #[test]
    fn an_entry_serializes_with_camel_case_fields() {
        let (_dir, paths) = world();

        let entries = ProfileSources::default().entries(&paths);

        assert_eq!(
            serde_json::to_value(&entries[0]).unwrap(),
            json!({
                "profile": {
                    "path": paths.home().join(".claude"),
                    "name": "Default",
                    "displayPath": "~/.claude",
                    "isDefault": true,
                },
                "origin": "default",
                "note": "Claude Code's own folder",
                "removable": false,
            })
        );
    }

    #[test]
    fn a_new_profile_must_be_an_existing_absolute_folder_not_listed_yet() {
        let (dir, paths) = world();
        let folder = make_dir(&dir.path().join("elsewhere/team"));
        let listed = make_dir(&dir.path().join("elsewhere/listed"));
        let known = discover(&paths, std::slice::from_ref(&listed));
        let default = make_dir(&paths.home().join(".claude"));
        let file = dir.path().join("elsewhere/a-file");
        fs::write(&file, "x").unwrap();

        assert_eq!(checked_new_profile(&paths, &known, &folder), Ok(folder));
        for (path, kind) in [
            (dir.path().join("elsewhere/gone"), ErrorKind::NotFound),
            (file, ErrorKind::NotFound),
            (PathBuf::from("relative/team"), ErrorKind::NotFound),
            (listed, ErrorKind::Invalid),
            (default, ErrorKind::Invalid),
        ] {
            let err = checked_new_profile(&paths, &known, &path).unwrap_err();

            assert_eq!(err.kind(), kind, "{}", path.display());
        }
    }

    #[test]
    fn a_profile_is_named_for_its_folder() {
        let (_dir, paths) = world();
        let home = paths.home().to_path_buf();
        for (folder, name, display_path) in [
            (".claude", "Default", "~/.claude"),
            (".claude-work", "Work", "~/.claude-work"),
            (
                ".claude_side-project",
                "Side-project",
                "~/.claude_side-project",
            ),
            (".custom", "Custom", "~/.custom"),
            ("team-profile", "Team-profile", "~/team-profile"),
        ] {
            let dir = home.join(folder);

            let info = ProfileInfo::new(&paths, &paths.profile(&dir));

            assert_eq!(
                info,
                ProfileInfo {
                    path: dir,
                    name: name.into(),
                    display_path: display_path.into(),
                    is_default: folder == ".claude",
                },
                "{folder}"
            );
        }
    }

    #[test]
    fn a_profile_serializes_with_camel_case_fields() {
        let (_dir, paths) = world();
        let dir = paths.home().join(".claude-work");

        assert_eq!(
            serde_json::to_value(ProfileInfo::new(&paths, &paths.profile(&dir))).unwrap(),
            json!({
                "path": dir,
                "name": "Work",
                "displayPath": "~/.claude-work",
                "isDefault": false,
            })
        );
    }

    #[test]
    fn the_home_folder_is_written_as_a_tilde() {
        let home = Path::new("/demo/home");
        for (path, expected) in [
            ("/demo/home", "~"),
            ("/demo/home/.claude", "~/.claude"),
            ("/demo/home/work/app", "~/work/app"),
            ("/demo/home2/app", "/demo/home2/app"),
            ("/elsewhere/app", "/elsewhere/app"),
            ("/demo", "/demo"),
        ] {
            assert_eq!(tildify(home, Path::new(path)), expected, "{path}");
        }
    }
}
