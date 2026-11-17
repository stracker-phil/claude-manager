//! Names of new and renamed items and files: what Claude Code accepts, the file an item's name gives, and the
//! name a copy gets when the original's is taken.

use crate::edits::draft::is_slug;
use crate::error::{AppError, AppResult};
use crate::scan::ItemType;

/// The longest skill or agent name Claude Code takes.
const MAX_SLUG_CHARS: usize = 64;
/// The longest file name the app makes.
const MAX_FILE_NAME_BYTES: usize = 255;
pub const MARKDOWN: &str = ".md";

/// The name without a `.md` the owner typed after it (rules, output styles, commands).
pub fn bare(item_type: ItemType, name: &str) -> String {
    let name = name.trim();
    match item_type {
        ItemType::Skill | ItemType::Agent => name.to_string(),
        _ => name.strip_suffix(MARKDOWN).unwrap_or(name).to_string(),
    }
}

/// What is wrong with `name` as the name of an item of `item_type`; `None` when it can be used.
pub fn item_name_error(item_type: ItemType, name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Name is required".into());
    }
    match item_type {
        ItemType::Skill | ItemType::Agent => {
            if name.chars().count() > MAX_SLUG_CHARS {
                Some(format!("At most {MAX_SLUG_CHARS} characters"))
            } else if !is_slug(name) {
                Some("Lowercase letters, digits and hyphens only".into())
            } else {
                None
            }
        }
        _ => file_name_error(&format!("{name}{MARKDOWN}")),
    }
}

/// What is wrong with `name` as the name of a new file in a folder; `None` when it can be used.
pub fn file_name_error(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Name is required".into());
    }
    if name.contains(['/', ':', '\\']) {
        return Some("A name without / or :".into());
    }
    if name.starts_with('.') {
        return Some("A name that doesn't start with a dot".into());
    }
    if name.chars().any(char::is_control) || name.trim() != name {
        return Some("No line breaks or spaces around the name".into());
    }
    if name.len() > MAX_FILE_NAME_BYTES {
        return Some("The name is too long".into());
    }
    None
}

/// The file an item of `item_type` named `name` is kept in, below its type's folder.
pub fn file_of(item_type: ItemType, name: &str) -> String {
    match item_type {
        ItemType::Skill => format!("{name}/SKILL.md"),
        _ => format!("{name}{MARKDOWN}"),
    }
}

/// The most copies a name is numbered up to.
const MAX_COPIES: usize = 1000;

/// `name-copy`, else `name-copy-2`, `name-copy-3`, … the first one `taken` leaves free; `invalid` when every
/// one is taken.
pub fn copy_name(name: &str, taken: impl Fn(&str) -> bool) -> AppResult<String> {
    let first = format!("{name}-copy");
    std::iter::once(first.clone())
        .chain((2..MAX_COPIES).map(|n| format!("{first}-{n}")))
        .find(|candidate| !taken(candidate))
        .ok_or_else(|| AppError::Invalid(format!("Every copy name of {name} is taken")))
}

/// A command's name as a skill's: `git:commit` → `git-commit`, lowercase.
pub fn skill_name_of_command(name: &str) -> String {
    name.replace([':', '/', ' ', '_'], "-").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLUG_RULE: &str = "Lowercase letters, digits and hyphens only";

    #[test]
    fn a_typed_md_ending_is_dropped_for_files_but_not_for_skills_and_agents() {
        for (item_type, typed, expected) in [
            (ItemType::Rule, "style.md", "style"),
            (ItemType::Rule, "  style.md  ", "style"),
            (ItemType::Rule, "style", "style"),
            (ItemType::OutputStyle, "terse.md", "terse"),
            (ItemType::Command, "standup.md", "standup"),
            (ItemType::Skill, "  release-notes ", "release-notes"),
            (ItemType::Skill, "notes.md", "notes.md"),
            (ItemType::Agent, "reviewer.md", "reviewer.md"),
        ] {
            assert_eq!(bare(item_type, typed), expected, "{item_type:?} {typed:?}");
        }
    }

    #[test]
    fn skill_and_agent_names_are_slugs_of_at_most_sixty_four_characters() {
        let longest = "a".repeat(64);
        let too_long = "a".repeat(65);
        for item_type in [ItemType::Skill, ItemType::Agent] {
            for (name, expected) in [
                ("", Some("Name is required")),
                ("release-notes", None),
                ("v2-draft", None),
                (longest.as_str(), None),
                (too_long.as_str(), Some("At most 64 characters")),
                ("Release", Some(SLUG_RULE)),
                ("two words", Some(SLUG_RULE)),
                ("under_score", Some(SLUG_RULE)),
                ("-leading", Some(SLUG_RULE)),
                ("trailing-", Some(SLUG_RULE)),
                ("double--hyphen", Some(SLUG_RULE)),
                ("with.dot", Some(SLUG_RULE)),
                ("a/b", Some(SLUG_RULE)),
            ] {
                assert_eq!(
                    item_name_error(item_type, name).as_deref(),
                    expected,
                    "{item_type:?} {name}"
                );
            }
        }
    }

    #[test]
    fn rule_and_output_style_names_follow_the_file_name_rules() {
        let longest = "a".repeat(252);
        let too_long = "a".repeat(253);
        for item_type in [ItemType::Rule, ItemType::OutputStyle] {
            for (name, expected) in [
                ("", Some("Name is required")),
                ("Testing Notes", None),
                ("api_style", None),
                (longest.as_str(), None),
                (too_long.as_str(), Some("The name is too long")),
                ("a/b", Some("A name without / or :")),
                ("a:b", Some("A name without / or :")),
                ("a\\b", Some("A name without / or :")),
                (".hidden", Some("A name that doesn't start with a dot")),
                (
                    "two\nlines",
                    Some("No line breaks or spaces around the name"),
                ),
            ] {
                assert_eq!(
                    item_name_error(item_type, name).as_deref(),
                    expected,
                    "{item_type:?} {name:?}"
                );
            }
        }
    }

    #[test]
    fn a_file_name_cannot_hold_a_path_a_dot_start_or_stray_whitespace() {
        let longest = "a".repeat(255);
        let too_long = "a".repeat(256);
        for (name, expected) in [
            ("", Some("Name is required")),
            ("notes.txt", None),
            ("Meeting notes 2.md", None),
            (longest.as_str(), None),
            (too_long.as_str(), Some("The name is too long")),
            ("sub/notes.txt", Some("A name without / or :")),
            ("c:notes", Some("A name without / or :")),
            ("sub\\notes", Some("A name without / or :")),
            (".env", Some("A name that doesn't start with a dot")),
            ("..", Some("A name that doesn't start with a dot")),
            (
                " notes.txt",
                Some("No line breaks or spaces around the name"),
            ),
            (
                "notes.txt ",
                Some("No line breaks or spaces around the name"),
            ),
            ("a\tb", Some("No line breaks or spaces around the name")),
        ] {
            assert_eq!(file_name_error(name).as_deref(), expected, "{name:?}");
        }
    }

    #[test]
    fn a_skill_lives_in_its_own_folder_and_every_other_item_in_a_markdown_file() {
        for (item_type, expected) in [
            (ItemType::Skill, "demo/SKILL.md"),
            (ItemType::Agent, "demo.md"),
            (ItemType::Rule, "demo.md"),
            (ItemType::OutputStyle, "demo.md"),
            (ItemType::Command, "demo.md"),
        ] {
            assert_eq!(file_of(item_type, "demo"), expected, "{item_type:?}");
        }
    }

    #[test]
    fn a_copy_takes_the_first_free_suffix() {
        for (taken, expected) in [
            (vec![], "notes-copy"),
            (vec!["notes-copy"], "notes-copy-2"),
            (vec!["notes-copy", "notes-copy-2"], "notes-copy-3"),
            (vec!["notes-copy", "notes-copy-3"], "notes-copy-2"),
            (vec!["notes", "notes-2"], "notes-copy"),
        ] {
            assert_eq!(
                copy_name("notes", |name| taken.contains(&name)).unwrap(),
                expected,
                "{taken:?}"
            );
        }
    }

    #[test]
    fn a_copy_name_errors_when_every_numbered_name_is_taken() {
        let err = copy_name("notes", |_| true).unwrap_err();

        assert!(
            matches!(&err, AppError::Invalid(message) if message == "Every copy name of notes is taken"),
            "{err:?}"
        );
    }

    #[test]
    fn a_commands_name_becomes_a_skill_slug() {
        for (command, expected) in [
            ("standup", "standup"),
            ("git:commit", "git-commit"),
            ("team/release_notes", "team-release-notes"),
            ("Daily Standup", "daily-standup"),
        ] {
            assert_eq!(skill_name_of_command(command), expected, "{command}");
        }
    }
}
