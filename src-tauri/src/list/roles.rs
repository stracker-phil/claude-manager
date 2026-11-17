//! What Claude Code does with a file no item stands for: an item imports it, a hook runs it, it is part of a skill,
//! or nothing loads it; and how a file's size reads.

use std::collections::HashMap;
use std::path::Path;

use super::Load;
use super::files::Location;
use crate::environment::{EnvItem, Environment, ItemState};
use crate::scan::{Import, ImportState, ItemType, Scan, Source};

/// What a file that no item stands for says.
pub const NOT_LOADED: &str = "Not loaded automatically; Claude reads it only when pointed to it";

/// Extensions Claude reads as text when a skill points to the file.
const TEXT_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];

/// A file's role: the row's second line and its load dot.
#[derive(Debug, Clone, PartialEq)]
pub struct FileRole {
    pub text: String,
    pub load: Option<Load>,
}

#[derive(Clone, Copy)]
struct Importer<'a> {
    name: &'a str,
    load: Option<Load>,
}

/// The environment's imports, hook commands and skill files, by the files they name.
pub struct FileRoles<'a> {
    importers: HashMap<&'a Path, Importer<'a>>,
    /// Each active hook's event and its commands, quotes and braces taken out.
    hooks: Vec<(&'a str, String)>,
    skill_files: HashMap<&'a Path, &'a str>,
}

impl<'a> FileRoles<'a> {
    pub fn new(environment: &'a Environment, scan: &'a Scan) -> Self {
        let by_id: HashMap<&str, &EnvItem> = environment
            .items
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect();
        let mut importers = HashMap::new();
        let mut skill_files = HashMap::new();
        for item in &scan.items {
            let Some(listed) = by_id.get(item.id.as_str()) else {
                continue;
            };
            let importer = Importer {
                name: listed.name.as_str(),
                load: item_load(listed),
            };
            collect_imports(&item.imports, importer, &mut importers);
            if item.item_type == ItemType::Skill {
                for file in &item.extra_files {
                    skill_files
                        .entry(file.as_path())
                        .or_insert(listed.name.as_str());
                }
            }
        }
        let hooks = environment
            .items
            .iter()
            .filter(|item| item.item_type == ItemType::Hook && item.state == ItemState::Active)
            .map(|item| (item.slug.as_str(), plain_command(&item.description)))
            .collect();
        Self {
            importers,
            hooks,
            skill_files,
        }
    }

    /// The role of `path`, a file no item stands for. Imports and skill files need no location; a hook command is
    /// matched only when `location` (the Files mode location listing the file) says how it may spell the path.
    pub fn of(&self, path: &Path, location: Option<&Location>) -> FileRole {
        if let Some(importer) = self.importers.get(path) {
            return FileRole {
                text: format!(
                    "Imported by {} · {}",
                    importer.name,
                    load_label(importer.load)
                ),
                load: importer.load,
            };
        }
        if let Some(event) = location.and_then(|location| self.hook_running(path, location)) {
            return FileRole {
                text: format!("Run by the {event} hook"),
                load: None,
            };
        }
        if let Some(skill) = self.skill_files.get(path) {
            return if is_text(path) {
                FileRole {
                    text: format!("Part of skill {skill} · read when the skill needs it"),
                    load: Some(Load::WhenUsed),
                }
            } else {
                FileRole {
                    text: format!("Part of skill {skill} · used when the skill runs it"),
                    load: None,
                }
            };
        }
        FileRole {
            text: NOT_LOADED.into(),
            load: None,
        }
    }

    /// The event of the first active hook whose command names `path`.
    fn hook_running(&self, path: &Path, location: &Location) -> Option<&'a str> {
        let spellings = spellings(path, location);
        self.hooks
            .iter()
            .find(|(_, command)| spellings.iter().any(|spelling| mentions(command, spelling)))
            .map(|(event, _)| *event)
    }
}

fn collect_imports<'a>(
    imports: &'a [Import],
    importer: Importer<'a>,
    found: &mut HashMap<&'a Path, Importer<'a>>,
) {
    for import in imports
        .iter()
        .filter(|import| import.state == ImportState::Loaded)
    {
        found.entry(import.path.as_path()).or_insert(importer);
        collect_imports(&import.imports, importer, found);
    }
}

/// What Claude Code does with `path`, a file no item stands for; `location` is the Files mode location listing it.
pub fn file_role(
    environment: &Environment,
    scan: &Scan,
    path: &Path,
    location: Option<&Location>,
) -> String {
    FileRoles::new(environment, scan).of(path, location).text
}

/// Whether an item's file puts tokens into every session, only when used, or neither.
fn item_load(item: &EnvItem) -> Option<Load> {
    load_of(
        item.state == ItemState::Active,
        item.cost.every_session,
        item.cost.when_used,
    )
}

/// Every session when it costs something there, else when used when it costs something then.
pub fn load_of(active: bool, every_session: u32, when_used: u32) -> Option<Load> {
    match (active, every_session, when_used) {
        (false, _, _) | (true, 0, 0) => None,
        (true, 0, _) => Some(Load::WhenUsed),
        _ => Some(Load::EverySession),
    }
}

/// How a load reads after a type or an importer: `Skill · Every session`.
pub fn load_label(load: Option<Load>) -> &'static str {
    match load {
        Some(Load::EverySession) => "Every session",
        Some(Load::WhenUsed) => "When used",
        None => "Not in context",
    }
}

/// A hook command without quotes and with `${VAR}` written `$VAR`, so paths compare as written.
fn plain_command(command: &str) -> String {
    let mut plain = command.replace(['"', '\''], "");
    for var in ["HOME", "CLAUDE_PROJECT_DIR", "CLAUDE_PLUGIN_ROOT"] {
        plain = plain.replace(&format!("${{{var}}}"), &format!("${var}"));
    }
    plain
}

/// How a hook command may name `path`: whole, below `~` or `$HOME`, below the project or the plugin's root.
fn spellings(path: &Path, location: &Location) -> Vec<String> {
    let mut found = vec![path.display().to_string()];
    if let Ok(rest) = path.strip_prefix(&location.home) {
        found.push(format!("~/{}", rest.display()));
        found.push(format!("$HOME/{}", rest.display()));
    }
    if let Ok(rest) = path.strip_prefix(&location.root) {
        let project = [Source::Project.key(), Source::ProjectLocal.key()];
        if location.is_plugin() {
            found.push(format!("$CLAUDE_PLUGIN_ROOT/{}", rest.display()));
        } else if project.contains(&location.key) {
            found.push(format!("$CLAUDE_PROJECT_DIR/{}", rest.display()));
        }
    }
    found
}

/// Whether `command` names `spelling` as a whole path (not `a.sh` inside `a.sh.bak`).
fn mentions(command: &str, spelling: &str) -> bool {
    command.match_indices(spelling).any(|(at, _)| {
        command[at + spelling.len()..]
            .chars()
            .next()
            .is_none_or(|next| next.is_whitespace() || ";|&)".contains(next))
    })
}

fn is_text(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| TEXT_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_is_every_session_when_it_costs_there_else_when_used_else_none() {
        for (active, every_session, when_used, expected) in [
            (true, 120, 0, Some(Load::EverySession)),
            (true, 30, 900, Some(Load::EverySession)),
            (true, 0, 900, Some(Load::WhenUsed)),
            (true, 0, 0, None),
            (false, 120, 900, None),
            (false, 0, 0, None),
        ] {
            assert_eq!(
                load_of(active, every_session, when_used),
                expected,
                "{active} {every_session} {when_used}"
            );
        }
    }

    #[test]
    fn a_load_reads_as_a_label() {
        for (load, expected) in [
            (Some(Load::EverySession), "Every session"),
            (Some(Load::WhenUsed), "When used"),
            (None, "Not in context"),
        ] {
            assert_eq!(load_label(load), expected, "{load:?}");
        }
    }
}
