//! The Markdown items of a `.claude`-shaped folder: rules, skills, agents, commands and output styles.

use std::path::Path;

use crate::claude_paths::ItemDirs;

use super::Scan;
use super::files::{all_files, is_markdown, relative_slug, stem, subfolders, walk};
use super::frontmatter;
use super::item::{Item, ItemType, Problem, ProblemKind, Source};
use super::{derive, imports};

const SKILL_FILE: &str = "SKILL.md";
const RULES_DEPTH: usize = 5;
const AGENTS_DEPTH: usize = 3;
const COMMANDS_DEPTH: usize = 4;
const SKILL_FILES_DEPTH: usize = 4;
const DESCRIPTION_LINE_CHARS: usize = 120;

/// Claude Code lists commands with the skills and runs them the same way.
pub const COMMAND_NOTICE: &str =
    "Claude Code merges commands into skills. Convert it to a skill to get a folder for its files.";

/// Where items are read from.
pub(super) struct Origin<'a> {
    pub source: &'a Source,
    /// For `~/` in imports.
    pub home: &'a Path,
    /// A plugin's name: its items are addressed as `name:item`.
    pub namespace: Option<&'a str>,
}

impl Origin<'_> {
    fn qualify(&self, name: &str) -> String {
        match self.namespace {
            Some(namespace) => format!("{namespace}:{name}"),
            None => name.to_string(),
        }
    }
}

/// Every Markdown item in `dirs`.
pub(super) fn scan_items(scan: &mut Scan, origin: &Origin, dirs: &ItemDirs) {
    rules(scan, origin, &dirs.rules);
    skills(scan, origin, &dirs.skills);
    agents(scan, origin, &dirs.agents);
    commands(scan, origin, &dirs.commands);
    output_styles(scan, origin, &dirs.output_styles);
}

/// The skill folders (`<name>/SKILL.md`) directly in `dir`.
pub(super) fn skills(scan: &mut Scan, origin: &Origin, dir: &Path) {
    for (folder, path) in subfolders(dir) {
        let file = path.join(SKILL_FILE);
        if !file.is_file() {
            continue;
        }
        let own = origin.qualify(&folder);
        let Some(mut item) = markdown_item(scan, origin, ItemType::Skill, &file, own) else {
            continue;
        };
        item.extra_files = all_files(&path, SKILL_FILES_DEPTH)
            .into_iter()
            .filter(|extra| *extra != file)
            .collect();
        scan.items.push(item);
    }
}

fn rules(scan: &mut Scan, origin: &Origin, dir: &Path) {
    for file in walk(dir, RULES_DEPTH, &is_markdown) {
        let relative = relative_slug(dir, &file);
        let Some(mut item) = markdown_item(scan, origin, ItemType::Rule, &file, relative) else {
            continue;
        };
        item.imports = imports::resolve(&file, &item.body, origin.home, &item.id, scan);
        scan.items.push(item);
    }
}

fn agents(scan: &mut Scan, origin: &Origin, dir: &Path) {
    for file in walk(dir, AGENTS_DEPTH, &is_markdown) {
        let own = origin.qualify(&stem(&file));
        if let Some(item) = markdown_item(scan, origin, ItemType::Agent, &file, own) {
            scan.items.push(item);
        }
    }
}

/// Commands; a subfolder becomes part of the name (`git/commit.md` → `git:commit`).
fn commands(scan: &mut Scan, origin: &Origin, dir: &Path) {
    for file in walk(dir, COMMANDS_DEPTH, &is_markdown) {
        let name = relative_slug(dir, &file)
            .trim_end_matches(".md")
            .replace('/', ":");
        let own = origin.qualify(&name);
        let Some(mut item) = markdown_item(scan, origin, ItemType::Command, &file, own) else {
            continue;
        };
        item.notice = Some(COMMAND_NOTICE.into());
        scan.items.push(item);
    }
}

fn output_styles(scan: &mut Scan, origin: &Origin, dir: &Path) {
    for file in walk(dir, 0, &is_markdown) {
        let own = origin.qualify(&stem(&file));
        if let Some(item) = markdown_item(scan, origin, ItemType::OutputStyle, &file, own) {
            scan.items.push(item);
        }
    }
}

/// The item of a Markdown file with frontmatter; `own_slug` is the slug its place gives it (`derive::fill`).
/// `None` when the file is missing or unreadable. A broken frontmatter is recorded as a problem of the item.
pub(super) fn markdown_item(
    scan: &mut Scan,
    origin: &Origin,
    item_type: ItemType,
    path: &Path,
    own_slug: String,
) -> Option<Item> {
    let text = scan.read_text(path)?;
    let mut parsed = frontmatter::parse(&text, item_type);
    let mut item = Item::for_file(
        origin.source.clone(),
        item_type,
        path,
        own_slug.clone(),
        String::new(),
    );
    if let Some(error) = parsed.error.take() {
        scan.problem(Problem {
            item: Some(item.id.clone()),
            ..Problem::new(path, ProblemKind::InvalidFrontmatter, error)
        });
    }
    derive::fill(&mut item, parsed, own_slug, origin.namespace);
    Some(item)
}

/// The first non-empty line of `body` without a heading's `#`s, shortened to one row.
pub(super) fn first_line(body: &str) -> String {
    let line = body
        .lines()
        .map(|line| line.trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .unwrap_or("");
    if line.chars().count() > DESCRIPTION_LINE_CHARS {
        let short: String = line.chars().take(DESCRIPTION_LINE_CHARS - 1).collect();
        format!("{short}…")
    } else {
        line.to_string()
    }
}
