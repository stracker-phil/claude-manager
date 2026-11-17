//! Where New Item, Duplicate, Move and Convert put an item: any profile's user folder, any recent project (and the
//! open one), and a project's files only the owner sees (CLAUDE.local.md). The page names a place; Rust only
//! accepts the places it listed, and knows where each item type lives in it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::claude_paths::{ClaudePaths, Profile, ProjectPaths};
use crate::edits::draft::FieldError;
use crate::edits::writer::{plain, resolved};
use crate::environment::profiles::{ProfileInfo, tildify};
use crate::environment::selection::{ProjectInfo, Selection};
use crate::error::{AppError, AppResult};
use crate::scan::{ItemType, Source};

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum PlaceKind {
    /// A profile's own folder.
    User,
    /// A project's shared files.
    Project,
    /// Project (Only You): the project's CLAUDE.local.md.
    ProjectLocal,
}

/// A place as the page names it: its kind and the profile or project folder.
#[derive(Serialize, Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlaceRef {
    pub kind: PlaceKind,
    pub root: PathBuf,
}

/// A place as pickers show it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PlaceInfo {
    pub place: PlaceRef,
    /// `User · Default`, `Project · acme-api`, `Project (Only You) · acme-api`.
    pub label: String,
    /// `~/.claude`.
    pub display_path: String,
    /// It belongs to the open environment, so what lands there is shown at once.
    pub current: bool,
    /// Only a CLAUDE.md file goes here.
    pub claude_md_only: bool,
}

/// Every place the open environment offers.
pub struct Places {
    profiles: Vec<Profile>,
    projects: Vec<PathBuf>,
    selection: Selection,
}

/// A place Rust listed, with what it needs to name files.
#[derive(Debug, Clone)]
pub struct Place {
    pub kind: PlaceKind,
    pub root: PathBuf,
    /// The profile whose user folder it is, or the open profile for a project.
    profile: Profile,
    project: Option<ProjectPaths>,
    pub label: String,
}

/// The types New Item makes, in the sheet's order.
pub const NEW_ITEM_TYPES: [ItemType; 5] = [
    ItemType::Skill,
    ItemType::Agent,
    ItemType::Rule,
    ItemType::OutputStyle,
    ItemType::ClaudeMd,
];

impl Places {
    /// The `profiles` (Default first) and the open project before the `recent` ones that still exist.
    pub fn new(profiles: Vec<Profile>, recent: &[PathBuf], selection: &Selection) -> Self {
        let mut projects: Vec<PathBuf> = selection.project.iter().cloned().collect();
        for project in recent.iter().filter(|project| project.is_dir()) {
            if !projects.contains(project) {
                projects.push(project.clone());
            }
        }
        Self {
            profiles,
            projects,
            selection: selection.clone(),
        }
    }

    /// Every place: each profile's user folder, then each project and its Project (Only You).
    pub fn all(&self, paths: &ClaudePaths) -> Vec<Place> {
        let open_profile = self.selection.profile(paths);
        let users = self.profiles.iter().map(|profile| Place {
            kind: PlaceKind::User,
            root: profile.dir().to_path_buf(),
            profile: profile.clone(),
            project: None,
            label: format!("User · {}", ProfileInfo::new(paths, profile).name),
        });
        let projects = self.projects.iter().flat_map(|root| {
            let name = ProjectInfo::new(paths, root).name;
            [PlaceKind::Project, PlaceKind::ProjectLocal].map(|kind| Place {
                kind,
                root: root.clone(),
                profile: open_profile.clone(),
                project: Some(paths.project(root)),
                label: match kind {
                    PlaceKind::ProjectLocal => format!("Project (Only You) · {name}"),
                    _ => format!("Project · {name}"),
                },
            })
        });
        users.chain(projects).collect()
    }

    /// The places as pickers show them.
    pub fn infos(&self, paths: &ClaudePaths) -> Vec<PlaceInfo> {
        self.all(paths)
            .iter()
            .map(|place| place.info(paths, &self.selection))
            .collect()
    }

    /// The listed place `place` names; `invalid` for any other folder.
    pub fn resolve(&self, paths: &ClaudePaths, place: &PlaceRef) -> AppResult<Place> {
        self.all(paths)
            .into_iter()
            .find(|known| known.kind == place.kind && known.root == place.root)
            .ok_or_else(|| {
                AppError::Invalid(format!(
                    "{} is not a profile or recent project",
                    place.root.display()
                ))
            })
    }

    /// The place an item of `source` in the open environment lives in; `None` for sources the owner doesn't
    /// keep (managed, synced, plugins, connectors, memory).
    pub fn of_source(&self, paths: &ClaudePaths, source: &Source) -> Option<Place> {
        let (kind, root) = match source {
            Source::User => (PlaceKind::User, self.selection.profile.clone()),
            Source::Project => (PlaceKind::Project, self.selection.project.clone()?),
            Source::ProjectLocal => (PlaceKind::ProjectLocal, self.selection.project.clone()?),
            _ => return None,
        };
        self.resolve(paths, &PlaceRef { kind, root }).ok()
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }
}

impl Place {
    pub fn reference(&self) -> PlaceRef {
        PlaceRef {
            kind: self.kind,
            root: self.root.clone(),
        }
    }

    fn info(&self, paths: &ClaudePaths, open: &Selection) -> PlaceInfo {
        PlaceInfo {
            place: self.reference(),
            label: self.label.clone(),
            display_path: tildify(paths.home(), &self.root),
            current: self.environment(open) == *open,
            claude_md_only: self.kind == PlaceKind::ProjectLocal,
        }
    }

    /// The environment that shows what lands here: a user folder with the open project, a project with the open
    /// profile.
    pub fn environment(&self, open: &Selection) -> Selection {
        match self.kind {
            PlaceKind::User => Selection {
                profile: self.root.clone(),
                project: open.project.clone(),
            },
            PlaceKind::Project | PlaceKind::ProjectLocal => Selection {
                profile: open.profile.clone(),
                project: Some(self.root.clone()),
            },
        }
    }

    /// The folder items of `item_type` live in; `None` when they don't go here.
    pub fn type_dir(&self, item_type: ItemType) -> Option<PathBuf> {
        let dirs = match (&self.kind, &self.project) {
            (PlaceKind::User, _) => self.profile.item_dirs(),
            (PlaceKind::Project, Some(project)) => project.item_dirs(),
            _ => return None,
        };
        match item_type {
            ItemType::Skill => Some(dirs.skills),
            ItemType::Agent => Some(dirs.agents),
            ItemType::Rule => Some(dirs.rules),
            ItemType::OutputStyle => Some(dirs.output_styles),
            ItemType::Command => Some(dirs.commands),
            _ => None,
        }
    }

    /// The place's CLAUDE.md: the profile's, the project's `CLAUDE.md`, or `CLAUDE.local.md`.
    pub fn claude_md(&self) -> Option<PathBuf> {
        match (&self.kind, &self.project) {
            (PlaceKind::User, _) => Some(self.profile.claude_md()),
            (PlaceKind::Project, Some(project)) => Some(project.claude_md()),
            (PlaceKind::ProjectLocal, Some(project)) => Some(project.local_claude_md()),
            _ => None,
        }
    }

    /// Whether items of `item_type` go here.
    pub fn takes(&self, item_type: ItemType) -> bool {
        match item_type {
            ItemType::ClaudeMd => self.claude_md().is_some(),
            other => self.type_dir(other).is_some(),
        }
    }

    /// Whether `path`, where an item of `item_type` would land, lies inside this place's folder: written without
    /// `..`, and still inside once links are resolved (a type folder that links elsewhere is the place's own).
    pub fn holds(&self, item_type: ItemType, path: &Path) -> bool {
        if plain(path).is_err() || !path.starts_with(&self.root) {
            return false;
        }
        let real = resolved(path);
        std::iter::once(self.root.clone())
            .chain(self.type_dir(item_type))
            .any(|base| real.starts_with(resolved(&base)))
    }
}

/// Why `item_type` can't go to `place`.
pub fn not_taken(item_type: ItemType, place: &Place) -> FieldError {
    let what = crate::scan::type_info(item_type).plural.to_lowercase();
    let message = if place.kind == PlaceKind::ProjectLocal {
        "Only a CLAUDE.md file goes in Project (Only You)".into()
    } else {
        format!("{} has no place for {what}", place.label)
    };
    FieldError::new("place", message)
}

/// Why a target outside `place` is refused.
pub fn outside(place: &Place) -> String {
    format!("It would land outside {}", place.label)
}
