//! What the detail links to: the item that wins over a shadowed one, and a skill's other files with the folder
//! New File starts from.

use std::fs;
use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::format_size;
use crate::environment::EnvItem;
use crate::environment::profiles::tildify;
use crate::list::{Places, SHADOWED_BY, file_id, folder_id, item_places};
use crate::navigation::RowTarget;
use crate::scan::{Item, ItemType};

/// The state note of a shadowed item with the winner as a link: `Shadowed by ` + `Release notes` + ` (Project)`.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct WinnerLink {
    pub before: String,
    pub label: String,
    pub after: String,
    pub target: RowTarget,
}

/// A file of a skill's folder besides `SKILL.md`; a click shows it in Files mode.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SkillFile {
    /// Relative to the skill's folder: `references/style.md`.
    pub label: String,
    /// `2.4 KB`; empty when the file can't be read.
    pub size: String,
    pub target: RowTarget,
}

pub fn winner_link(winner: &EnvItem) -> WinnerLink {
    WinnerLink {
        before: format!("{SHADOWED_BY} "),
        label: winner.name.clone(),
        after: format!(" ({})", winner.source_label),
        target: RowTarget::item(winner),
    }
}

/// A skill's other files, each pointing to its row in Files mode.
pub fn skill_files(scanned: &Item, listed: &EnvItem, home: &Path) -> Vec<SkillFile> {
    if scanned.item_type != ItemType::Skill {
        return Vec::new();
    }
    let folder = scanned.path.as_deref().and_then(Path::parent);
    let places = item_places(listed);
    scanned
        .extra_files
        .iter()
        .map(|file| SkillFile {
            label: match folder.and_then(|folder| file.strip_prefix(folder).ok()) {
                Some(relative) => relative.display().to_string(),
                None => tildify(home, file),
            },
            size: fs::metadata(file)
                .map(|meta| format_size(meta.len()))
                .unwrap_or_default(),
            target: RowTarget {
                id: file_id(file),
                places: Places {
                    item: None,
                    file: places.files.as_ref().map(|_| file_id(file)),
                    ..places.clone()
                },
                every_session: false,
            },
        })
        .collect()
}

/// The row New File in this skill starts from: the skill's folder, while the app may write it.
pub fn new_file_row(scanned: &Item) -> Option<String> {
    if scanned.item_type != ItemType::Skill || scanned.read_only {
        return None;
    }
    scanned
        .path
        .as_deref()
        .and_then(Path::parent)
        .map(folder_id)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::cost::Cost;
    use crate::environment::ItemState;
    use crate::scan::Source;

    fn skill_in(source: Source, path: &Path) -> Item {
        Item {
            path: Some(path.to_path_buf()),
            ..Item::new(
                source,
                ItemType::Skill,
                "release-notes",
                "release-notes".into(),
                "Release notes".into(),
            )
        }
    }

    fn listed(item: &Item) -> EnvItem {
        EnvItem::new(
            item,
            Cost {
                every_session: 30,
                when_used: 900,
            },
            ItemState::Active,
            None,
        )
    }

    #[test]
    fn a_winner_link_splits_the_state_note_around_the_winners_name() {
        let winner = skill_in(
            Source::Project,
            Path::new("/w/home/projects/app/.claude/skills/release-notes/SKILL.md"),
        );
        let winner = listed(&winner);

        let link = winner_link(&winner);

        assert_eq!(
            (
                link.before.as_str(),
                link.label.as_str(),
                link.after.as_str()
            ),
            ("Shadowed by ", "Release notes", " (Project)")
        );
        assert_eq!(link.target, RowTarget::item(&winner));
        assert_eq!(link.target.id, "project/skill/release-notes");
        assert_eq!(
            format!("{}{}{}", link.before, link.label, link.after),
            "Shadowed by Release notes (Project)"
        );
    }

    #[test]
    fn a_winner_link_serializes_with_the_names_the_page_reads() {
        let winner = skill_in(Source::User, Path::new("/w/home/.claude/skills/r/SKILL.md"));

        let value = serde_json::to_value(winner_link(&listed(&winner))).unwrap();

        assert_eq!(value["before"], json!("Shadowed by "));
        assert_eq!(value["label"], json!("Release notes"));
        assert_eq!(value["after"], json!(" (User)"));
        assert_eq!(value["target"]["id"], json!("user/skill/release-notes"));
    }

    #[test]
    fn a_skills_files_are_labelled_relative_to_its_folder_with_their_size_and_a_file_target() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("skills/release-notes");
        let style = folder.join("references/style.md");
        let script = folder.join("scripts/collect.sh");
        std::fs::create_dir_all(style.parent().unwrap()).unwrap();
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&style, vec![b'a'; 2_400]).unwrap();
        std::fs::write(&script, "echo hi\n").unwrap();
        let skill = Item {
            extra_files: vec![style.clone(), script.clone()],
            ..skill_in(Source::User, &folder.join("SKILL.md"))
        };
        let env = listed(&skill);

        let files = skill_files(&skill, &env, dir.path());

        assert_eq!(
            files,
            [
                SkillFile {
                    label: "references/style.md".into(),
                    size: "2.4 KB".into(),
                    target: RowTarget {
                        id: file_id(&style),
                        places: Places {
                            sources: Some("user".into()),
                            types: Some("skill".into()),
                            files: Some("user".into()),
                            item: None,
                            file: Some(file_id(&style)),
                        },
                        every_session: false,
                    },
                },
                SkillFile {
                    label: "scripts/collect.sh".into(),
                    size: "8 B".into(),
                    target: RowTarget {
                        id: file_id(&script),
                        places: Places {
                            sources: Some("user".into()),
                            types: Some("skill".into()),
                            files: Some("user".into()),
                            item: None,
                            file: Some(file_id(&script)),
                        },
                        every_session: false,
                    },
                },
            ]
        );
    }

    #[test]
    fn a_file_outside_the_skills_folder_is_labelled_with_a_tilde_and_a_missing_one_has_no_size() {
        let home = Path::new("/w/home");
        let shared = PathBuf::from("/w/home/shared/glossary.md");
        let skill = Item {
            extra_files: vec![shared],
            ..skill_in(
                Source::User,
                Path::new("/w/home/.claude/skills/release-notes/SKILL.md"),
            )
        };

        let files = skill_files(&skill, &listed(&skill), home);

        assert_eq!(
            files
                .iter()
                .map(|file| (file.label.as_str(), file.size.as_str()))
                .collect::<Vec<_>>(),
            [("~/shared/glossary.md", "")]
        );
    }

    #[test]
    fn a_connectors_file_target_has_no_files_place() {
        let skill = Item {
            extra_files: vec![PathBuf::from("/w/x/a.md")],
            ..skill_in(Source::Connectors, Path::new("/w/x/SKILL.md"))
        };

        let files = skill_files(&skill, &listed(&skill), Path::new("/w/home"));

        assert_eq!(files[0].target.places.file, None);
        assert_eq!(files[0].target.places.files, None);
    }

    #[test]
    fn only_skills_have_files() {
        for item_type in [ItemType::Rule, ItemType::Agent, ItemType::Command] {
            let item = Item {
                extra_files: vec![PathBuf::from("/w/home/.claude/a.md")],
                path: Some(PathBuf::from("/w/home/.claude/x.md")),
                ..Item::new(Source::User, item_type, "x", "x".into(), "x".into())
            };

            assert_eq!(
                skill_files(&item, &listed(&item), Path::new("/w/home")),
                Vec::<SkillFile>::new(),
                "{item_type:?}"
            );
            assert_eq!(new_file_row(&item), None, "{item_type:?}");
        }
    }

    #[test]
    fn new_file_starts_from_the_skills_folder_while_the_app_may_write_it() {
        let skill = skill_in(
            Source::User,
            Path::new("/w/home/.claude/skills/release-notes/SKILL.md"),
        );
        let read_only = Item {
            read_only: true,
            ..skill.clone()
        };
        let pathless = Item {
            path: None,
            ..skill.clone()
        };

        assert_eq!(
            new_file_row(&skill).as_deref(),
            Some("folder:/w/home/.claude/skills/release-notes")
        );
        assert_eq!(new_file_row(&read_only), None);
        assert_eq!(new_file_row(&pathless), None);
    }
}
