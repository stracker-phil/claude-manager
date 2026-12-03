//! The detail pane's content for a list row: an item's title, lead, property table, body as a block tree
//! (ADR 0018) with its Outline, imports, readable settings and raw source; a file's text. Pure but for reading
//! the file a row stands for (`file.rs`); `commands.rs` holds the Tauri commands.

mod blocks;
pub mod commands;
pub(crate) mod config;
pub mod facts;
pub mod file;
pub mod item;
pub mod links;
mod markdown;
pub mod properties;
mod reasons;
pub(crate) mod secrets;
mod setting_keys;
mod settings;

use std::path::PathBuf;

use serde::Serialize;
use ts_rs::TS;

use crate::claude_paths::ClaudePaths;
use crate::environment::Environment;
use crate::environment::selection::Selection;
use crate::error::{AppError, AppResult};
use crate::list::Icon;
use crate::scan::Scan;

use blocks::{Block, OutlineEntry};
use facts::{BodyCaption, DetailFacts, Issue};
use links::{SkillFile, WinnerLink};
use properties::{Property, PropertyGroup};

/// What the detail pane shows for a row.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ItemDetail {
    /// The row id it was asked for.
    pub id: String,
    pub icon: Icon,
    pub title: String,
    /// The type's label (`Skill`), or `File`.
    pub kind_label: String,
    pub source_label: Option<String>,
    /// How Claude Code addresses it, unless it repeats the title.
    pub slug: Option<String>,
    /// The description, as the lead paragraph.
    pub lead: Option<String>,
    /// What Claude Code does with it that the owner should know (commands merge into skills).
    pub notice: Option<String>,
    /// Why it doesn't load, or that nothing loads a file.
    pub state_note: Option<String>,
    /// A shadowed item's state note with the winner as a link.
    pub winner: Option<WinnerLink>,
    /// The fact row under the lead: its costs and issue count; items only.
    pub facts: Option<DetailFacts>,
    /// What is wrong with it: the scan's problems and a failed connection.
    pub issues: Vec<Issue>,
    /// When and why it loads, for an item that loads (`Loads when Claude works with src/**`, `Imported by
    /// CLAUDE.md`).
    pub load_reason: Option<String>,
    /// The frontmatter fields (and what the item adds, like a rule's globs), empty ones left out.
    pub properties: Vec<Property>,
    pub cost: Option<DetailCost>,
    pub path: Option<PathBuf>,
    /// The path with `~` for the home folder.
    pub display_path: Option<String>,
    /// The display path for the kind line, its middle folded: `~/…/agents/reviewer.md`.
    pub short_path: Option<String>,
    pub read_only: bool,
    pub body: Vec<Block>,
    /// The caption above a Markdown body: `Instructions` or `Content`, and its tokens.
    pub body_caption: Option<BodyCaption>,
    pub outline: Vec<OutlineEntry>,
    /// A skill's other files.
    pub files: Vec<SkillFile>,
    /// The row New File in this skill starts from (the skill's folder); none for what can't take files.
    pub new_file_row: Option<String>,
    /// Readable settings, an MCP server's or a hook's entry.
    pub groups: Vec<PropertyGroup>,
    /// A CLAUDE.md file's, rule's or memory note's imports, nested ones after their parent.
    pub imports: Vec<ImportEntry>,
    /// The raw text Show Source switches to.
    pub source: Option<SourceText>,
    /// Why Edit is off for the row (a read-only source, an entry inside a JSON file); missing when it can be
    /// edited. Filled by `item_detail`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edit_blocked: Option<String>,
}

/// An item's cost as the detail states it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DetailCost {
    /// `≈ 120`; `None` when nothing loads every session.
    pub every_session: Option<String>,
    pub when_used: Option<String>,
    /// It counts towards the totals (it loads in this environment).
    pub counted: bool,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ImportEntry {
    /// The import's row in Sources and Types mode.
    pub row_id: String,
    /// The file's row in Files mode.
    pub file_row_id: String,
    /// `@docs/architecture.md`.
    pub reference: String,
    pub display_path: String,
    /// 0 for the item's own imports.
    pub depth: u32,
    /// Why it doesn't load (missing, unreadable, too deep).
    pub problem: Option<String>,
    /// Its every-session cost while it loads.
    pub figure: String,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SourceText {
    pub text: String,
    /// `markdown`, `json`, `shell`; `None` for plain text.
    pub language: Option<String>,
}

/// Where the detail reads from.
pub struct DetailContext<'a> {
    pub paths: &'a ClaudePaths,
    pub selection: &'a Selection,
    pub environment: &'a Environment,
    pub scan: &'a Scan,
}

/// The detail of the row `id`: an item id, `file:<path>`, `import:<parent>:<path>`; `not_found` for a row the
/// environment doesn't have.
pub fn for_row(context: &DetailContext, id: &str) -> AppResult<ItemDetail> {
    if let Some(found) = item::by_id(context, id) {
        return Ok(found);
    }
    if let Some(path) = id.strip_prefix("file:") {
        return file::file_row(context, id, &PathBuf::from(path));
    }
    if let Some(path) = import_path(id) {
        return file::import_row(context, id, &path);
    }
    Err(not_found(id))
}

/// The file or folder the row `id` stands for, when the environment knows it.
pub fn row_path(context: &DetailContext, id: &str) -> AppResult<PathBuf> {
    if let Some(path) = item::path_of(context, id) {
        return Ok(path);
    }
    let path = id
        .strip_prefix("file:")
        .or_else(|| id.strip_prefix("folder:"))
        .map(PathBuf::from)
        .or_else(|| import_path(id))
        .ok_or_else(|| not_found(id))?;
    if file::is_known(context, &path) {
        Ok(path)
    } else {
        Err(not_found(id))
    }
}

/// `import:<parent row>:<absolute path>` → the path.
pub fn import_path(id: &str) -> Option<PathBuf> {
    let rest = id.strip_prefix("import:")?;
    let at = rest.rfind(":/")?;
    Some(PathBuf::from(&rest[at + 1..]))
}

/// `~/work/demo/.claude/agents/reviewer.md` → `~/…/agents/reviewer.md`: the root, then the last folder and the
/// file; short paths stay as they are.
pub fn short_path(display: &str) -> String {
    let parts: Vec<&str> = display.split('/').collect();
    if parts.len() <= 4 {
        return display.to_string();
    }
    format!("{}/…/{}", parts[0], parts[parts.len() - 2..].join("/"))
}

pub fn not_found(id: &str) -> AppError {
    AppError::NotFound(format!("Nothing in this environment is {id}"))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::cost::{self, ContentKind, Cost};
    use crate::detail::markdown::parse as parse_markdown;
    use crate::detail::properties::{Pair, PropertyValue};
    use crate::environment::profiles::tildify;
    use crate::environment::session::EnvironmentState;
    use crate::environment::{EnvItem, ItemState, ProfileInfo};
    use crate::error::ErrorKind;
    use crate::list::{Places, file_id};
    use crate::navigation::RowTarget;
    use crate::scan::{Field, Import, ImportState, Item, ItemType, Problem, ProblemKind, Source};
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    const CORE: u32 = 16_000;
    const COMMAND_NOTICE: &str = "Claude Code merges commands into skills. Convert it to a skill to get a folder for its files.";
    const SKILL_DESCRIPTION: &str = "Drafts release notes from the merged changes since the last tag, grouped by feature, fix and chore.";

    type Spec = (Item, Cost, ItemState, Option<&'static str>);

    fn item(source: Source, item_type: ItemType, key: &str, slug: &str, name: &str) -> Item {
        Item::new(source, item_type, key, slug.into(), name.into())
    }

    fn at(item: Item, path: &str) -> Item {
        Item {
            path: Some(PathBuf::from(path)),
            ..item
        }
    }

    fn spec(item: Item, every_session: u32, when_used: u32, state: ItemState) -> Spec {
        (
            item,
            Cost {
                every_session,
                when_used,
            },
            state,
            None,
        )
    }

    fn shadowed(mut spec: Spec, by: &'static str) -> Spec {
        spec.3 = Some(by);
        spec
    }

    fn import(reference: &str, state: ImportState, text: &str, imports: Vec<Import>) -> Import {
        Import {
            reference: reference.into(),
            path: PathBuf::from(format!("/w/home/.claude/{reference}")),
            state,
            text: text.into(),
            imports,
        }
    }

    fn text_row(key: &str, label: &str, text: &str) -> Property {
        Property::new(key, label, PropertyValue::text(text))
    }

    fn list_row(key: &str, label: &str, items: &[&str], code: bool) -> Property {
        Property::new(
            key,
            label,
            PropertyValue::List {
                items: items.iter().map(|item| item.to_string()).collect(),
                code,
            },
        )
    }

    fn field_row(row: Property) -> Property {
        Property {
            shows_key: true,
            ..row
        }
    }

    fn derived_row(row: Property) -> Property {
        Property {
            derived: true,
            ..row
        }
    }

    fn file_target(file: &str, location: &str) -> RowTarget {
        RowTarget {
            id: file_id(Path::new(file)),
            places: Places {
                sources: Some(location.into()),
                types: Some("skill".into()),
                files: Some(location.into()),
                item: None,
                file: Some(file_id(Path::new(file))),
            },
            every_session: false,
        }
    }

    /// A hand-built environment under `/w`; nothing in it exists on disk.
    struct Hand {
        paths: ClaudePaths,
        selection: Selection,
        environment: Environment,
        scan: Scan,
    }

    impl Hand {
        fn new(specs: Vec<Spec>) -> Self {
            let paths = ClaudePaths::in_world(Path::new("/w"));
            let environment = Environment {
                profile: ProfileInfo::new(&paths, &paths.default_profile()),
                project: None,
                items: specs
                    .iter()
                    .map(|(item, cost, state, by)| {
                        EnvItem::new(item, *cost, *state, (*by).map(String::from))
                    })
                    .collect(),
                problems: Vec::new(),
                totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
                model: None,
                output_style: None,
                connectors_pending: false,
                measure: crate::environment::Measure::new(None, None, &cost::Budget::from(0)),
            };
            Self {
                selection: Selection {
                    profile: paths.default_profile().dir().to_path_buf(),
                    project: None,
                },
                paths,
                environment,
                scan: Scan {
                    items: specs.into_iter().map(|spec| spec.0).collect(),
                    problems: Vec::new(),
                    connectors_pending: false,
                    plugins: Vec::new(),
                },
            }
        }

        fn context(&self) -> DetailContext<'_> {
            DetailContext {
                paths: &self.paths,
                selection: &self.selection,
                environment: &self.environment,
                scan: &self.scan,
            }
        }

        fn detail(&self, id: &str) -> ItemDetail {
            for_row(&self.context(), id).unwrap_or_else(|e| panic!("{id}: {e}"))
        }

        fn path(&self, id: &str) -> AppResult<PathBuf> {
            row_path(&self.context(), id)
        }
    }

    fn release_notes_pair() -> Hand {
        Hand::new(vec![
            shadowed(
                spec(
                    item(
                        Source::User,
                        ItemType::Skill,
                        "release-notes",
                        "release-notes",
                        "Release notes",
                    ),
                    30,
                    900,
                    ItemState::Shadowed,
                ),
                "project/skill/release-notes",
            ),
            spec(
                item(
                    Source::Project,
                    ItemType::Skill,
                    "release-notes",
                    "release-notes",
                    "Release notes",
                ),
                30,
                1200,
                ItemState::Active,
            ),
        ])
    }

    #[test]
    fn a_shadowed_item_names_its_winner_and_does_not_count() {
        let hand = release_notes_pair();

        let loser = hand.detail("user/skill/release-notes");
        let winner = hand.detail("project/skill/release-notes");

        assert_eq!(
            loser.state_note.as_deref(),
            Some("Shadowed by Release notes (Project)")
        );
        assert_eq!(
            loser.cost,
            Some(DetailCost {
                every_session: Some("≈ 30".into()),
                when_used: Some("≈ 900".into()),
                counted: false,
            })
        );
        assert_eq!(winner.state_note, None);
        assert_eq!(
            winner.cost,
            Some(DetailCost {
                every_session: Some("≈ 30".into()),
                when_used: Some("≈ 1.2k".into()),
                counted: true,
            })
        );
    }

    #[test]
    fn an_item_that_does_not_load_says_why() {
        for (item_type, source, key, state, expected) in [
            (
                ItemType::McpServer,
                Source::Project,
                "acme-db",
                ItemState::NeedsApproval,
                "Waiting for approval in Claude Code",
            ),
            (
                ItemType::OutputStyle,
                Source::User,
                "concise",
                ItemState::InactiveStyle,
                "Not the chosen output style",
            ),
            (
                ItemType::Skill,
                Source::User,
                "lost",
                ItemState::Shadowed,
                "Shadowed",
            ),
        ] {
            let hand = Hand::new(vec![spec(
                item(source, item_type, key, key, "Name"),
                1,
                0,
                state,
            )]);
            let id = hand.environment.items[0].id.clone();

            assert_eq!(
                hand.detail(&id).state_note.as_deref(),
                Some(expected),
                "{state:?}"
            );
        }
    }

    #[test]
    fn a_cost_of_nothing_is_left_out_of_the_detail() {
        let hand = Hand::new(vec![spec(
            item(
                Source::User,
                ItemType::Settings,
                "settings.json",
                "settings.json",
                "settings.json",
            ),
            0,
            0,
            ItemState::Active,
        )]);

        assert_eq!(
            hand.detail("user/settings/settings.json").cost,
            Some(DetailCost {
                every_session: None,
                when_used: None,
                counted: true,
            })
        );
    }

    #[test]
    fn the_head_shows_kind_source_slug_and_the_trimmed_description_as_lead() {
        let described = Item {
            description: "  Drafts notes.  \n".into(),
            ..at(
                item(
                    Source::Project,
                    ItemType::Skill,
                    "release-notes",
                    "release-notes",
                    "Release notes",
                ),
                "/w/home/projects/app/.claude/skills/release-notes/SKILL.md",
            )
        };
        let hand = Hand::new(vec![spec(described, 5, 0, ItemState::Active)]);

        let detail = hand.detail("project/skill/release-notes");

        assert_eq!(
            (
                detail.title.as_str(),
                detail.kind_label.as_str(),
                detail.source_label.as_deref(),
                detail.slug.as_deref(),
                detail.lead.as_deref(),
                detail.icon,
                detail.read_only,
            ),
            (
                "Release notes",
                "Skill",
                Some("Project"),
                Some("release-notes"),
                Some("Drafts notes."),
                Icon::Skill,
                false
            )
        );
        assert_eq!(
            detail.path.as_deref(),
            Some(Path::new(
                "/w/home/projects/app/.claude/skills/release-notes/SKILL.md"
            ))
        );
        assert_eq!(
            detail.display_path.as_deref(),
            Some("~/projects/app/.claude/skills/release-notes/SKILL.md")
        );
    }

    #[test]
    fn a_slug_that_repeats_the_title_in_any_case_is_left_out_and_a_blank_description_is_no_lead() {
        let blank = Item {
            description: "   ".into(),
            ..item(Source::User, ItemType::Rule, "commit", "commit", "Commit")
        };
        let hand = Hand::new(vec![spec(blank, 1, 0, ItemState::Active)]);

        let detail = hand.detail("user/rule/commit");

        assert_eq!(detail.slug, None);
        assert_eq!(detail.lead, None);
    }

    #[test]
    fn settings_hooks_and_servers_have_no_lead_even_with_a_description() {
        for (item_type, key) in [
            (ItemType::Settings, "settings.json"),
            (ItemType::Hook, "Stop"),
            (ItemType::McpServer, "docs"),
        ] {
            let described = Item {
                description: "model, outputStyle".into(),
                ..item(Source::User, item_type, key, key, "Some name")
            };
            let id = described.id.clone();
            let hand = Hand::new(vec![spec(described, 1, 0, ItemState::Active)]);

            assert_eq!(hand.detail(&id).lead, None, "{item_type:?}");
        }
    }

    #[test]
    fn only_markdown_items_have_a_body_and_an_outline() {
        let markdown = Item {
            body: "# Review\n\nLook closely.".into(),
            ..item(
                Source::User,
                ItemType::Agent,
                "reviewer",
                "reviewer",
                "Reviewer",
            )
        };
        let settings = Item {
            body: "# Not markdown".into(),
            ..item(
                Source::User,
                ItemType::Settings,
                "settings.json",
                "settings.json",
                "settings.json",
            )
        };
        let hand = Hand::new(vec![
            spec(markdown, 1, 0, ItemState::Active),
            spec(settings, 0, 0, ItemState::Active),
        ]);

        let agent = hand.detail("user/agent/reviewer");
        let file = hand.detail("user/settings/settings.json");

        assert_eq!(
            agent.outline,
            [OutlineEntry {
                id: "review".into(),
                level: 1,
                text: "Review".into(),
            }]
        );
        assert_eq!(agent.body.len(), 2);
        assert_eq!(file.body, Vec::<Block>::new());
        assert_eq!(file.outline, Vec::<OutlineEntry>::new());
    }

    #[test]
    fn a_rule_without_a_paths_field_lists_the_globs_it_applies_to() {
        let rule = Item {
            paths: vec!["src/**".into(), "tests/**".into()],
            ..item(Source::User, ItemType::Rule, "scoped", "scoped", "Scoped")
        };
        let hand = Hand::new(vec![spec(rule, 1, 0, ItemState::Active)]);

        assert_eq!(
            hand.detail("user/rule/scoped").properties,
            [list_row(
                "paths",
                "Applies to",
                &["src/**", "tests/**"],
                true
            )]
        );
    }

    #[test]
    fn a_rule_with_a_paths_field_shows_its_globs_once() {
        let rule = Item {
            paths: vec!["src/**".into()],
            fields: vec![Field {
                key: "paths".into(),
                value: json!(["src/**"]),
            }],
            ..item(Source::User, ItemType::Rule, "scoped", "scoped", "Scoped")
        };
        let hand = Hand::new(vec![spec(rule, 1, 0, ItemState::Active)]);

        assert_eq!(
            hand.detail("user/rule/scoped").properties,
            [field_row(list_row(
                "paths",
                "Applies to",
                &["src/**"],
                true
            ))]
        );
    }

    #[test]
    fn a_skills_files_are_listed_relative_to_its_folder_or_with_a_tilde_and_stay_out_of_the_properties()
     {
        let skill = Item {
            extra_files: vec![
                PathBuf::from("/w/home/.claude/skills/notes/scripts/collect.sh"),
                PathBuf::from("/w/home/.claude/skills/notes/template.md"),
                PathBuf::from("/w/home/shared/glossary.md"),
                PathBuf::from("/elsewhere/data.csv"),
            ],
            ..at(
                item(Source::User, ItemType::Skill, "notes", "notes", "Notes"),
                "/w/home/.claude/skills/notes/SKILL.md",
            )
        };
        let hand = Hand::new(vec![spec(skill, 1, 0, ItemState::Active)]);

        let detail = hand.detail("user/skill/notes");

        let skill_file = |label: &str, file: &str| SkillFile {
            label: label.into(),
            size: String::new(),
            target: file_target(file, "user"),
        };
        assert_eq!(
            detail.files,
            [
                skill_file(
                    "scripts/collect.sh",
                    "/w/home/.claude/skills/notes/scripts/collect.sh"
                ),
                skill_file("template.md", "/w/home/.claude/skills/notes/template.md"),
                skill_file("~/shared/glossary.md", "/w/home/shared/glossary.md"),
                skill_file("/elsewhere/data.csv", "/elsewhere/data.csv"),
            ]
        );
        assert!(detail.properties.iter().all(|row| row.key != "files"));
        assert_eq!(
            detail.new_file_row.as_deref(),
            Some("folder:/w/home/.claude/skills/notes")
        );
    }

    #[test]
    fn a_memory_note_shows_when_it_was_updated() {
        let note = Item {
            modified: Some(1_700_049_600_000),
            ..item(
                Source::Memory,
                ItemType::MemoryNote,
                "MEMORY.md",
                "MEMORY.md",
                "Memory index",
            )
        };
        let hand = Hand::new(vec![spec(note, 1, 0, ItemState::Active)]);

        assert_eq!(
            hand.detail("memory/memory/MEMORY.md").properties,
            [text_row("modified", "Updated", "Nov 15, 2023")]
        );
    }

    #[test]
    fn imports_come_depth_first_with_the_row_ids_the_list_gives_them() {
        let claude_md = Item {
            imports: vec![
                import(
                    "docs/glossary.md",
                    ImportState::Loaded,
                    &"x".repeat(36),
                    vec![import("docs/missing.md", ImportState::Missing, "", vec![])],
                ),
                import("docs/locked.md", ImportState::Unreadable, "", vec![]),
                import("docs/deep.md", ImportState::TooDeep, "", vec![]),
            ],
            ..at(
                item(
                    Source::User,
                    ItemType::ClaudeMd,
                    "CLAUDE.md",
                    "CLAUDE.md",
                    "CLAUDE.md",
                ),
                "/w/home/.claude/CLAUDE.md",
            )
        };
        let hand = Hand::new(vec![spec(claude_md, 10, 0, ItemState::Active)]);
        let parent = "user/claude-md/CLAUDE.md";
        let glossary = format!("import:{parent}:/w/home/.claude/docs/glossary.md");

        let imports = hand.detail(parent).imports;

        assert_eq!(
            imports,
            [
                ImportEntry {
                    row_id: glossary.clone(),
                    file_row_id: "file:/w/home/.claude/docs/glossary.md".into(),
                    reference: "docs/glossary.md".into(),
                    display_path: "~/.claude/docs/glossary.md".into(),
                    depth: 0,
                    problem: None,
                    figure: "10".into(),
                },
                ImportEntry {
                    row_id: format!("import:{glossary}:/w/home/.claude/docs/missing.md"),
                    file_row_id: "file:/w/home/.claude/docs/missing.md".into(),
                    reference: "docs/missing.md".into(),
                    display_path: "~/.claude/docs/missing.md".into(),
                    depth: 1,
                    problem: Some("Missing".into()),
                    figure: String::new(),
                },
                ImportEntry {
                    row_id: format!("import:{parent}:/w/home/.claude/docs/locked.md"),
                    file_row_id: "file:/w/home/.claude/docs/locked.md".into(),
                    reference: "docs/locked.md".into(),
                    display_path: "~/.claude/docs/locked.md".into(),
                    depth: 0,
                    problem: Some("Can't read it".into()),
                    figure: String::new(),
                },
                ImportEntry {
                    row_id: format!("import:{parent}:/w/home/.claude/docs/deep.md"),
                    file_row_id: "file:/w/home/.claude/docs/deep.md".into(),
                    reference: "docs/deep.md".into(),
                    display_path: "~/.claude/docs/deep.md".into(),
                    depth: 0,
                    problem: Some("Not loaded: Claude Code follows imports only 5 deep".into()),
                    figure: String::new(),
                },
            ]
        );
    }

    #[test]
    fn a_settings_item_without_an_object_config_has_no_groups() {
        for config in [None, Some(json!("nope")), Some(json!([1]))] {
            let settings = Item {
                config: config.clone(),
                ..item(
                    Source::User,
                    ItemType::Settings,
                    "settings.json",
                    "settings.json",
                    "settings.json",
                )
            };
            let hand = Hand::new(vec![spec(settings, 0, 0, ItemState::Active)]);

            assert_eq!(
                hand.detail("user/settings/settings.json").groups,
                Vec::<PropertyGroup>::new(),
                "{config:?}"
            );
        }
    }

    #[test]
    fn a_servers_and_a_hooks_source_is_their_entry_as_pretty_json() {
        let server = Item {
            config: Some(json!({ "command": "node", "args": ["a.js"] })),
            ..item(
                Source::Project,
                ItemType::McpServer,
                "notes",
                "notes",
                "notes",
            )
        };
        let hook = Item {
            config: Some(json!({ "hooks": [{ "type": "command", "command": "say done" }] })),
            ..item(Source::User, ItemType::Hook, "Stop", "Stop", "Stop")
        };
        let hand = Hand::new(vec![
            spec(server, 1, 0, ItemState::Active),
            spec(hook, 1, 0, ItemState::Active),
        ]);

        assert_eq!(
            hand.detail("project/mcp-server/notes").source,
            Some(SourceText {
                text: "{\n  \"command\": \"node\",\n  \"args\": [\n    \"a.js\"\n  ]\n}".into(),
                language: Some("json".into()),
            })
        );
        assert_eq!(
            hand.detail("user/hook/Stop").source,
            Some(SourceText {
                text: "{\n  \"hooks\": [\n    {\n      \"type\": \"command\",\n      \"command\": \"say done\"\n    }\n  ]\n}".into(),
                language: Some("json".into()),
            })
        );
    }

    #[test]
    fn an_item_detail_serializes_with_the_names_the_page_reads() {
        let rule = Item {
            body: "# Hi\n\ntext".into(),
            ..at(
                item(Source::User, ItemType::Rule, "r", "r-rule", "R"),
                "/w/home/.claude/rules/r.md",
            )
        };
        let hand = Hand::new(vec![spec(rule, 5, 0, ItemState::Active)]);

        let json = serde_json::to_value(hand.detail("user/rule/r")).unwrap();

        assert_eq!(
            json,
            json!({
                "id": "user/rule/r",
                "icon": "rule",
                "title": "R",
                "kindLabel": "Rule",
                "sourceLabel": "User",
                "slug": "r-rule",
                "lead": null,
                "notice": null,
                "stateNote": null,
                "winner": null,
                "facts": {
                    "costs": ["5 every session"],
                    "counted": true,
                    "issues": "No issues",
                    "tone": null,
                },
                "issues": [],
                "loadReason": "Loads at session start",
                "properties": [],
                "cost": { "everySession": "≈ 5", "whenUsed": null, "counted": true },
                "path": "/w/home/.claude/rules/r.md",
                "displayPath": "~/.claude/rules/r.md",
                "shortPath": "~/.claude/rules/r.md",
                "readOnly": false,
                "body": [
                    {
                        "kind": "heading",
                        "level": 1,
                        "id": "hi",
                        "content": [{ "kind": "text", "text": "Hi" }]
                    },
                    { "kind": "paragraph", "content": [{ "kind": "text", "text": "text" }] },
                ],
                "bodyCaption": {
                    "label": "Content",
                    "tokens": format!(
                        "{} tokens",
                        cost::compact(cost::estimate("# Hi\n\ntext", ContentKind::Prose))
                    ),
                },
                "outline": [{ "id": "hi", "level": 1, "text": "Hi" }],
                "files": [],
                "newFileRow": null,
                "groups": [],
                "imports": [],
                "source": null,
            })
        );
    }

    #[test]
    fn edit_blocked_is_sent_only_when_the_row_cannot_be_edited() {
        let rule = at(
            item(Source::User, ItemType::Rule, "r", "r-rule", "R"),
            "/w/home/.claude/rules/r.md",
        );
        let hand = Hand::new(vec![spec(rule, 5, 0, ItemState::Active)]);
        let mut detail = hand.detail("user/rule/r");

        assert_eq!(
            serde_json::to_value(&detail).unwrap().get("editBlocked"),
            None
        );

        detail.edit_blocked = Some("Managed by your organization; read-only".into());

        assert_eq!(
            serde_json::to_value(&detail).unwrap()["editBlocked"],
            json!("Managed by your organization; read-only")
        );
    }

    #[test]
    fn an_import_entry_and_a_source_text_serialize_in_camel_case() {
        let entry = ImportEntry {
            row_id: "import:p:/a.md".into(),
            file_row_id: "file:/a.md".into(),
            reference: "a.md".into(),
            display_path: "/a.md".into(),
            depth: 1,
            problem: None,
            figure: "3".into(),
        };
        let source = SourceText {
            text: "x".into(),
            language: None,
        };

        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "rowId": "import:p:/a.md",
                "fileRowId": "file:/a.md",
                "reference": "a.md",
                "displayPath": "/a.md",
                "depth": 1,
                "problem": null,
                "figure": "3",
            })
        );
        assert_eq!(
            serde_json::to_value(&source).unwrap(),
            json!({ "text": "x", "language": null })
        );
    }

    #[test]
    fn an_items_path_and_the_files_it_stands_on_resolve_but_a_connector_has_none() {
        let claude_md = Item {
            imports: vec![import(
                "docs/glossary.md",
                ImportState::Loaded,
                "x",
                vec![import("docs/deeper.md", ImportState::Missing, "", vec![])],
            )],
            ..at(
                item(
                    Source::User,
                    ItemType::ClaudeMd,
                    "CLAUDE.md",
                    "CLAUDE.md",
                    "CLAUDE.md",
                ),
                "/w/home/.claude/CLAUDE.md",
            )
        };
        let connector = item(
            Source::Connectors,
            ItemType::McpServer,
            "notion",
            "notion",
            "notion",
        );
        let hand = Hand::new(vec![
            spec(claude_md, 1, 0, ItemState::Active),
            spec(connector, 1, 0, ItemState::Active),
        ]);
        let glossary = "import:user/claude-md/CLAUDE.md:/w/home/.claude/docs/glossary.md";

        for (id, expected) in [
            ("user/claude-md/CLAUDE.md", "/w/home/.claude/CLAUDE.md"),
            (
                "file:/w/home/.claude/CLAUDE.md",
                "/w/home/.claude/CLAUDE.md",
            ),
            (glossary, "/w/home/.claude/docs/glossary.md"),
            (
                &format!("import:{glossary}:/w/home/.claude/docs/deeper.md"),
                "/w/home/.claude/docs/deeper.md",
            ),
        ] {
            assert_eq!(hand.path(id).unwrap(), Path::new(expected), "{id}");
        }
        for id in [
            "connectors/mcp-server/notion",
            "nonsense",
            "",
            "import:no-path",
        ] {
            assert_eq!(
                hand.path(id).unwrap_err().kind(),
                ErrorKind::NotFound,
                "{id:?}"
            );
        }
    }

    #[test]
    fn a_shadowed_item_links_to_its_winner_and_the_winner_has_no_link() {
        let hand = release_notes_pair();

        let loser = hand.detail("user/skill/release-notes");
        let winner = hand.detail("project/skill/release-notes");

        assert_eq!(
            loser.winner,
            Some(WinnerLink {
                before: "Shadowed by ".into(),
                label: "Release notes".into(),
                after: " (Project)".into(),
                target: RowTarget {
                    id: "project/skill/release-notes".into(),
                    places: Places {
                        sources: Some("project".into()),
                        types: Some("skill".into()),
                        files: Some("project".into()),
                        item: Some("project/skill/release-notes".into()),
                        file: None,
                    },
                    every_session: true,
                },
            })
        );
        assert_eq!(winner.winner, None);
        assert_eq!(loser.load_reason, None);
        assert!(!loser.facts.unwrap().counted);
    }

    #[test]
    fn a_long_display_path_folds_its_middle_and_a_short_one_stays() {
        for (display, expected) in [
            ("~/.claude/CLAUDE.md", "~/.claude/CLAUDE.md"),
            ("~/.claude/rules/r.md", "~/.claude/rules/r.md"),
            ("/w/CLAUDE.md", "/w/CLAUDE.md"),
            (
                "~/work/demo/.claude/agents/reviewer.md",
                "~/…/agents/reviewer.md",
            ),
            ("/w/home/projects/app/CLAUDE.md", "/…/app/CLAUDE.md"),
        ] {
            assert_eq!(short_path(display), expected, "{display}");
        }
    }

    #[test]
    fn the_kind_line_path_is_the_folded_display_path() {
        let agent = at(
            item(
                Source::Project,
                ItemType::Agent,
                "reviewer",
                "reviewer",
                "Reviewer",
            ),
            "/w/home/projects/app/.claude/agents/reviewer.md",
        );
        let hand = Hand::new(vec![spec(agent, 5, 0, ItemState::Active)]);

        let detail = hand.detail("project/agent/reviewer");

        assert_eq!(detail.short_path.as_deref(), Some("~/…/agents/reviewer.md"));
        assert_eq!(
            detail.display_path.as_deref(),
            Some("~/projects/app/.claude/agents/reviewer.md")
        );
    }

    #[test]
    fn an_agent_without_a_model_or_tools_shows_what_it_inherits_after_its_fields() {
        let agent = Item {
            fields: vec![
                Field {
                    key: "color".into(),
                    value: json!("blue"),
                },
                Field {
                    key: "background".into(),
                    value: json!(true),
                },
            ],
            ..item(
                Source::User,
                ItemType::Agent,
                "reviewer",
                "reviewer",
                "Reviewer",
            )
        };
        let hand = Hand::new(vec![spec(agent, 5, 0, ItemState::Active)]);

        let properties = hand.detail("user/agent/reviewer").properties;

        assert_eq!(
            properties
                .iter()
                .map(|row| (row.key.as_str(), row.shows_key, row.derived))
                .collect::<Vec<_>>(),
            [
                ("color", true, false),
                ("background", true, false),
                ("model", true, true),
                ("tools", true, true),
            ]
        );
        assert_eq!(
            properties[0].value,
            PropertyValue::Swatch {
                name: "blue".into(),
                swatch: Some("blue".into()),
            }
        );
        assert_eq!(properties[1].value, PropertyValue::Flag { on: true });
    }

    #[test]
    fn a_scan_problem_of_the_item_is_an_issue_and_sets_the_facts_tone() {
        let claude_md = at(
            item(
                Source::User,
                ItemType::ClaudeMd,
                "CLAUDE.md",
                "CLAUDE.md",
                "CLAUDE.md",
            ),
            "/w/home/.claude/CLAUDE.md",
        );
        let mut hand = Hand::new(vec![spec(claude_md, 10, 0, ItemState::Active)]);
        hand.environment.problems = vec![Problem {
            kind: ProblemKind::BrokenImport,
            message: "docs/missing.md is missing".into(),
            path: Some(PathBuf::from("/w/home/.claude/CLAUDE.md")),
            item: None,
        }];

        let detail = hand.detail("user/claude-md/CLAUDE.md");

        assert_eq!(
            detail.issues,
            [Issue {
                message: "docs/missing.md is missing".into(),
                severity: facts::Severity::Warning,
                field: None,
                ranges: Vec::new(),
            }]
        );
        let facts = detail.facts.unwrap();
        assert_eq!(facts.issues, "1 issue");
        assert_eq!(facts.tone, Some(facts::Severity::Warning));
    }

    enum Project {
        None,
        Northwind,
        Acme,
    }

    struct Demo {
        _dir: tempfile::TempDir,
        world: DemoWorld,
        state: EnvironmentState,
    }

    fn demo(project: Project) -> Demo {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let project = match project {
            Project::None => None,
            Project::Northwind => Some(world.northwind()),
            Project::Acme => Some(world.acme()),
        };
        let state = listed_environment(
            world.paths(),
            Selection {
                profile: world.default_profile().dir().to_path_buf(),
                project,
            },
        );
        Demo {
            _dir: dir,
            world,
            state,
        }
    }

    impl Demo {
        fn with<R>(&self, view: impl FnOnce(&DetailContext) -> R) -> R {
            self.state
                .with_scan(self.world.paths(), CORE, |environment, scan, selection| {
                    view(&DetailContext {
                        paths: self.world.paths(),
                        selection,
                        environment: &environment,
                        scan,
                    })
                })
        }

        fn id(&self, source: Source, item_type: ItemType, slug: &str) -> String {
            self.with(|context| {
                context
                    .environment
                    .items
                    .iter()
                    .find(|item| {
                        item.source == source && item.item_type == item_type && item.slug == slug
                    })
                    .map(|item| item.id.clone())
                    .unwrap_or_else(|| panic!("no {item_type:?} `{slug}`"))
            })
        }

        fn detail(&self, id: &str) -> ItemDetail {
            self.with(|context| for_row(context, id))
                .unwrap_or_else(|e| panic!("{id}: {e}"))
        }

        fn error(&self, id: &str) -> AppError {
            self.with(|context| for_row(context, id)).unwrap_err()
        }

        fn path(&self, id: &str) -> AppResult<PathBuf> {
            self.with(|context| row_path(context, id))
        }

        fn profile(&self) -> PathBuf {
            self.world.default_profile().dir().to_path_buf()
        }

        fn skill_folder(&self) -> PathBuf {
            self.world
                .default_profile()
                .skills_dir()
                .join("release-notes")
        }

        fn add_to_skill_folder(&self, name: &str, bytes: &[u8]) -> String {
            let path = self.skill_folder().join(name);
            fs::write(&path, bytes).unwrap();
            file_id(&path)
        }
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_release_notes_skill_shows_its_head_properties_body_cost_and_source() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Skill, "release-notes");
        let file = demo.skill_folder().join("SKILL.md");

        let detail = demo.detail(&id);

        assert_eq!(detail.id, id);
        assert_eq!(
            (
                detail.icon,
                detail.title.as_str(),
                detail.kind_label.as_str(),
                detail.source_label.as_deref(),
                detail.slug.as_deref(),
                detail.lead.as_deref(),
                detail.notice.as_deref(),
                detail.state_note.as_deref(),
                detail.read_only,
            ),
            (
                Icon::Skill,
                "Release notes",
                "Skill",
                Some("User"),
                Some("release-notes"),
                Some(SKILL_DESCRIPTION),
                None,
                None,
                false
            )
        );
        assert_eq!(detail.path.as_deref(), Some(file.as_path()));
        assert_eq!(
            detail.display_path.as_deref(),
            Some("~/.claude/skills/release-notes/SKILL.md")
        );
        assert_eq!(
            detail.properties,
            [
                field_row(list_row(
                    "allowed-tools",
                    "Allowed tools",
                    &["Bash(git log:*)", "Read"],
                    true
                )),
                derived_row(text_row("invocation", "Invocation", "Claude or you")),
            ]
        );
        assert_eq!(
            detail
                .files
                .iter()
                .map(|file| file.label.as_str())
                .collect::<Vec<_>>(),
            ["scripts/collect.sh", "template.md"]
        );
        assert_eq!(
            detail.outline,
            [OutlineEntry {
                id: "release-notes".into(),
                level: 1,
                text: "Release notes".into(),
            }]
        );
        assert_eq!(detail.body.len(), 2);
        assert!(matches!(
            &detail.body[1],
            Block::List {
                ordered: true,
                start: Some(1),
                items,
            } if items.len() == 3
        ));
        assert_eq!(
            detail.source,
            Some(SourceText {
                text: read(&file),
                language: Some("markdown".into()),
            })
        );
        let cost = detail.cost.unwrap();
        assert!(cost.counted);
        assert!(cost.every_session.is_some());
        assert_eq!(detail.groups, Vec::<PropertyGroup>::new());
        assert_eq!(detail.imports, Vec::<ImportEntry>::new());
    }

    #[test]
    fn the_demo_test_writer_lists_its_unknown_tool_and_its_broken_link_as_issues() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Agent, "test-writer");
        let text = read(&demo.profile().join("agents/test-writer.md"));
        let link = "../guides/testing.md";
        let body_start = text.rfind("---\n").unwrap() + "---\n".len();
        let link_start = text.find(link).unwrap() - body_start;
        let line = text[body_start..body_start + link_start]
            .matches('\n')
            .count()
            + 1;

        let detail = demo.detail(&id);

        assert_eq!(
            detail.issues,
            [
                Issue::new(
                    facts::Severity::Warning,
                    Some("tools"),
                    "Unknown tool “Grepp”"
                ),
                Issue {
                    ranges: vec![facts::TextRange {
                        from: link_start as u32,
                        to: (link_start + link.len()) as u32,
                    }],
                    ..Issue::new(
                        facts::Severity::Warning,
                        Some("body"),
                        format!("Broken reference: {link} doesn't exist (line {line})")
                    )
                },
            ]
        );
        let facts = detail.facts.unwrap();
        assert_eq!(facts.issues, "2 issues");
        assert_eq!(facts.tone, Some(facts::Severity::Warning));
    }

    #[test]
    fn the_demo_code_reviewer_has_no_issues() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Agent, "code-reviewer");

        let detail = demo.detail(&id);

        assert_eq!(detail.issues, Vec::<Issue>::new());
        let facts = detail.facts.unwrap();
        assert_eq!((facts.issues.as_str(), facts.tone), ("No issues", None));
    }

    #[test]
    fn an_issue_with_ranges_serializes_them_as_from_and_to_offsets() {
        let issue = Issue {
            ranges: vec![facts::TextRange { from: 3, to: 9 }],
            ..Issue::new(facts::Severity::Hint, Some("body"), "Look here")
        };

        assert_eq!(
            serde_json::to_value(&issue).unwrap(),
            json!({
                "message": "Look here",
                "severity": "hint",
                "field": "body",
                "ranges": [{ "from": 3, "to": 9 }],
            })
        );
    }

    #[test]
    fn a_command_carries_the_notice_that_claude_code_merges_it_into_skills() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Command, "standup");

        let detail = demo.detail(&id);

        assert_eq!(detail.kind_label, "Command");
        assert_eq!(detail.notice.as_deref(), Some(COMMAND_NOTICE));
        assert_eq!(
            detail.lead.as_deref(),
            Some("Summarizes yesterday's commits for the daily standup.")
        );
        assert_eq!(
            detail.properties,
            [derived_row(text_row(
                "invocation",
                "Invocation",
                "Claude or you"
            ))]
        );
    }

    #[test]
    fn a_rule_lists_its_path_globs_as_applies_to() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Rule, "typescript.md");

        let detail = demo.detail(&id);

        assert_eq!(
            detail.properties,
            [field_row(list_row(
                "paths",
                "Applies to",
                &["**/*.ts", "**/*.tsx"],
                true
            ))]
        );
        assert_eq!(detail.lead.as_deref(), Some("TypeScript"));
    }

    #[test]
    fn the_project_claude_md_lists_its_imports_and_the_broken_one_says_missing() {
        let demo = demo(Project::Northwind);
        let id = demo.id(Source::Project, ItemType::ClaudeMd, "CLAUDE.md");
        let architecture = demo.world.northwind().join("docs/architecture.md");
        let glossary = demo.world.northwind().join("docs/missing-glossary.md");

        let imports = demo.detail(&id).imports;

        assert_eq!(
            imports,
            [
                ImportEntry {
                    row_id: format!("import:{id}:{}", architecture.display()),
                    file_row_id: format!("file:{}", architecture.display()),
                    reference: "docs/architecture.md".into(),
                    display_path: "~/Projects/northwind-notes/docs/architecture.md".into(),
                    depth: 0,
                    problem: None,
                    figure: cost::compact(cost::estimate(&read(&architecture), ContentKind::Prose)),
                },
                ImportEntry {
                    row_id: format!("import:{id}:{}", glossary.display()),
                    file_row_id: format!("file:{}", glossary.display()),
                    reference: "docs/missing-glossary.md".into(),
                    display_path: "~/Projects/northwind-notes/docs/missing-glossary.md".into(),
                    depth: 0,
                    problem: Some("Missing".into()),
                    figure: String::new(),
                },
            ]
        );
    }

    #[test]
    fn the_user_settings_read_as_general_permissions_environment_hooks_and_plugins() {
        let demo = demo(Project::None);
        let id = demo.id(Source::User, ItemType::Settings, "settings.json");
        let file = demo.world.default_profile().settings();

        let detail = demo.detail(&id);

        let group = |title: &str, rows: Vec<Property>| PropertyGroup {
            title: title.into(),
            rows,
        };
        assert_eq!(
            detail.groups,
            [
                group(
                    "General",
                    vec![
                        text_row("model", "Model", "opus").described(Some(
                            "The model new sessions start with, until you pick another with /model"
                        )),
                        text_row("outputStyle", "Output style", "Concise")
                            .described(Some("The output style that shapes how Claude answers")),
                    ]
                ),
                group(
                    "Permissions",
                    vec![
                        list_row(
                            "allow",
                            "Allow",
                            &["Bash(git status)", "Bash(bun test:*)", "Read"],
                            true
                        )
                        .described(Some("Tool uses Claude runs without asking")),
                        list_row("deny", "Deny", &["Read(./.env)"], true)
                            .described(Some("Tool uses Claude never runs")),
                    ]
                ),
                group(
                    "Environment",
                    vec![
                        Property::new(
                            "env",
                            "Variables",
                            PropertyValue::Pairs {
                                pairs: vec![Pair {
                                    key: "EXAMPLE_LOG_LEVEL".into(),
                                    value: "info".into(),
                                    masked: false,
                                }]
                            }
                        )
                        .described(Some("Environment variables every session gets"))
                    ]
                ),
                group(
                    "Hooks",
                    vec![
                        list_row(
                            "hooks.PostToolUse",
                            "PostToolUse",
                            &["Edit|Write → bunx prettier --write \"$CLAUDE_FILE_PATHS\""],
                            true
                        )
                        .described(Some(
                            "After Claude used a tool; its output joins the context"
                        )),
                        list_row("hooks.Stop", "Stop", &["say done"], true)
                            .described(Some("When Claude finishes its answer")),
                    ]
                ),
                group(
                    "Plugins",
                    vec![
                        list_row("enabled", "On", &["review-kit"], false)
                            .described(Some("Plugins this file turns on")),
                        list_row("disabled", "Off", &["lint-helpers"], false)
                            .described(Some("Plugins this file turns off")),
                    ]
                ),
            ]
        );
        assert_eq!(detail.body, Vec::<Block>::new());
        assert_eq!(detail.lead, None);
        assert_eq!(
            detail.source,
            Some(SourceText {
                text: read(&file),
                language: Some("json".into()),
            })
        );
    }

    #[test]
    fn an_mcp_server_of_a_file_reads_as_a_server_group_with_its_entry_as_source() {
        let demo = demo(Project::Northwind);
        let id = demo.id(Source::Project, ItemType::McpServer, "notes-index");

        let detail = demo.detail(&id);

        assert_eq!(
            detail.groups,
            [PropertyGroup {
                title: "Server".into(),
                rows: vec![
                    text_row("transport", "Transport", "stdio"),
                    Property::new("command", "Command", PropertyValue::code("node")),
                    list_row("args", "Arguments", &["tools/notes-index.js"], true),
                ],
            }]
        );
        assert_eq!(
            detail.source,
            Some(SourceText {
                text: "{\n  \"command\": \"node\",\n  \"args\": [\n    \"tools/notes-index.js\"\n  ]\n}".into(),
                language: Some("json".into()),
            })
        );
        assert_eq!(detail.body, Vec::<Block>::new());
    }

    #[test]
    fn a_connector_reads_its_url_and_status_and_has_no_file() {
        let demo = demo(Project::None);
        let id = demo.id(
            Source::Connectors,
            ItemType::McpServer,
            "claude.ai Example Calendar",
        );

        let detail = demo.detail(&id);

        assert_eq!(
            detail.groups,
            [PropertyGroup {
                title: "Server".into(),
                rows: vec![
                    text_row("transport", "Transport", "HTTP"),
                    Property::new(
                        "url",
                        "URL",
                        PropertyValue::code("https://calendar.example.com/mcp")
                    ),
                    text_row("status", "Status", "Needs authentication"),
                ],
            }]
        );
        assert_eq!((detail.path, detail.display_path), (None, None));
        assert_eq!(detail.source_label.as_deref(), Some("Connectors"));
        assert!(detail.read_only);
    }

    #[test]
    fn a_hook_shows_when_it_runs_and_what_it_runs() {
        let demo = demo(Project::None);
        let post = demo.id(Source::User, ItemType::Hook, "PostToolUse");
        let stop = demo.id(Source::User, ItemType::Hook, "Stop");

        let post = demo.detail(&post);
        let stop = demo.detail(&stop);

        assert_eq!(post.title, "PostToolUse · Edit|Write");
        assert_eq!(
            post.groups,
            [
                PropertyGroup {
                    title: "When".into(),
                    rows: vec![
                        text_row("event", "Event", "PostToolUse"),
                        Property::new("matcher", "Matcher", PropertyValue::code("Edit|Write")),
                    ],
                },
                PropertyGroup {
                    title: "Runs".into(),
                    rows: vec![Property::new(
                        "hooks.0",
                        "Command",
                        PropertyValue::code("bunx prettier --write \"$CLAUDE_FILE_PATHS\"")
                    )],
                },
            ]
        );
        assert_eq!(
            stop.groups,
            [
                PropertyGroup {
                    title: "When".into(),
                    rows: vec![text_row("event", "Event", "Stop")],
                },
                PropertyGroup {
                    title: "Runs".into(),
                    rows: vec![Property::new(
                        "hooks.0",
                        "Command",
                        PropertyValue::code("say done")
                    )],
                },
            ]
        );
    }

    #[test]
    fn the_file_row_of_a_settings_file_or_of_a_file_with_one_item_shows_that_item() {
        let demo = demo(Project::None);
        let settings = demo.id(Source::User, ItemType::Settings, "settings.json");
        let rule = demo.id(Source::User, ItemType::Rule, "typescript.md");

        for item_id in [settings, rule] {
            let file = demo.path(&item_id).unwrap();
            let file_row = file_id(&file);

            let by_file = demo.detail(&file_row);

            let mut by_item = demo.detail(&item_id);
            by_item.id = file_row;
            assert_eq!(by_file, by_item, "{item_id}");
        }
    }

    #[test]
    fn the_file_row_of_a_json_file_with_several_items_says_what_it_defines() {
        let demo = demo(Project::Acme);
        let file = demo.world.acme().join(".mcp.json");
        let names: Vec<String> = demo.with(|context| {
            context
                .environment
                .items
                .iter()
                .filter(|item| item.path.as_deref() == Some(file.as_path()))
                .map(|item| item.name.clone())
                .collect()
        });
        assert_eq!(names.len(), 2);

        let detail = demo.detail(&file_id(&file));

        assert_eq!(
            detail.state_note,
            Some(format!("Defines {}", names.join(", ")))
        );
        assert_eq!(detail.title, ".mcp.json");
        assert_eq!(detail.kind_label, "File");
        assert_eq!(detail.icon, Icon::File);
        assert_eq!(detail.cost, None);
        assert_eq!(detail.groups, Vec::<PropertyGroup>::new());
        assert_eq!(
            detail.body,
            [Block::Code {
                language: Some("json".into()),
                text: read(&file).trim_end_matches('\n').into(),
            }]
        );
        assert_eq!(detail.source, None);
    }

    #[test]
    fn a_file_no_item_stands_for_says_who_imports_it_and_renders_markdown_with_its_source() {
        let demo = demo(Project::None);
        let file = demo.profile().join("notes/writing-style.md");
        let text = read(&file);

        let detail = demo.detail(&file_id(&file));

        assert_eq!(
            detail.state_note.as_deref(),
            Some("Imported by CLAUDE.md · Every session")
        );
        assert_eq!(
            (
                detail.title.as_str(),
                detail.kind_label.as_str(),
                detail.icon,
                detail.slug,
                detail.lead,
                detail.notice,
                detail.cost,
            ),
            (
                "writing-style.md",
                "File",
                Icon::File,
                None,
                None,
                None,
                None
            )
        );
        assert_eq!(detail.body, parse_markdown(&text));
        assert_eq!(
            detail.outline,
            crate::detail::blocks::outline(&parse_markdown(&text))
        );
        assert_eq!(
            detail.source,
            Some(SourceText {
                text,
                language: Some("markdown".into()),
            })
        );
        assert_eq!(
            detail.display_path.as_deref(),
            Some("~/.claude/notes/writing-style.md")
        );
    }

    #[test]
    fn a_shell_script_shows_as_one_shell_code_block_without_a_source() {
        let demo = demo(Project::None);
        let script = demo.skill_folder().join("scripts/collect.sh");

        let detail = demo.detail(&file_id(&script));

        assert_eq!(
            detail.body,
            [Block::Code {
                language: Some("shell".into()),
                text: read(&script).trim_end_matches('\n').into(),
            }]
        );
        assert_eq!(detail.source, None);
        assert_eq!(
            detail.state_note.as_deref(),
            Some("Part of skill Release notes · used when the skill runs it")
        );
        assert_eq!(detail.outline, Vec::<OutlineEntry>::new());
    }

    #[test]
    fn other_files_show_as_code_in_the_language_of_their_extension() {
        let demo = demo(Project::None);
        let cases = [
            ("notes.txt", None),
            ("README", None),
            ("data.yaml", Some("yaml")),
            ("run.bash", Some("shell")),
            ("run.zsh", Some("shell")),
            ("Data.JSON", Some("json")),
        ];
        let ids: Vec<String> = cases
            .iter()
            .map(|(name, _)| demo.add_to_skill_folder(name, b"first\n\nlast\n\n"))
            .collect();

        for ((name, language), id) in cases.iter().zip(&ids) {
            assert_eq!(
                demo.detail(id).body,
                [Block::Code {
                    language: language.map(String::from),
                    text: "first\n\nlast".into(),
                }],
                "{name}"
            );
        }
    }

    #[test]
    fn a_file_over_512_kib_is_not_shown_and_one_of_exactly_512_kib_is() {
        let demo = demo(Project::None);
        let big = demo.add_to_skill_folder("big.txt", &vec![b'a'; 512 * 1024 + 1]);
        let exact = demo.add_to_skill_folder("exact.txt", &vec![b'a'; 512 * 1024]);

        let too_large = demo.detail(&big);
        let fits = demo.detail(&exact);

        assert_eq!(
            too_large.notice.as_deref(),
            Some("Too large to show (512 KB).")
        );
        assert_eq!(too_large.body, Vec::<Block>::new());
        assert_eq!(too_large.source, None);
        assert_eq!(fits.notice, None);
        assert_eq!(fits.body.len(), 1);
    }

    #[test]
    fn a_known_file_that_was_deleted_says_the_file_is_missing() {
        let demo = demo(Project::None);
        let script = demo.skill_folder().join("scripts/collect.sh");
        let id = file_id(&script);
        demo.detail(&id);
        fs::remove_file(&script).unwrap();

        let detail = demo.detail(&id);

        assert_eq!(detail.notice.as_deref(), Some("The file is missing."));
        assert_eq!(
            detail.state_note.as_deref(),
            Some("Part of skill Release notes · used when the skill runs it")
        );
        assert_eq!(detail.body, Vec::<Block>::new());
    }

    #[test]
    fn a_file_that_is_not_text_says_so() {
        let demo = demo(Project::None);
        let id = demo.add_to_skill_folder("blob.bin", &[0xff, 0xfe, 0x00, 0x80]);

        let detail = demo.detail(&id);

        assert_eq!(detail.notice.as_deref(), Some("Not a text file."));
        assert_eq!(detail.body, Vec::<Block>::new());
        assert_eq!(
            detail.state_note.as_deref(),
            Some("Part of skill Release notes · used when the skill runs it")
        );
    }

    #[test]
    fn an_import_row_shows_the_imported_file_and_a_missing_one_only_says_missing() {
        let demo = demo(Project::Northwind);
        let claude_md = demo.id(Source::Project, ItemType::ClaudeMd, "CLAUDE.md");
        let imports = demo.detail(&claude_md).imports;
        let architecture = demo.world.northwind().join("docs/architecture.md");
        let text = read(&architecture);

        let loaded = demo.detail(&imports[0].row_id);
        let missing = demo.detail(&imports[1].row_id);

        assert_eq!(loaded.id, imports[0].row_id);
        assert_eq!(loaded.title, "architecture.md");
        assert_eq!(loaded.state_note, None);
        assert_eq!(loaded.load_reason.as_deref(), Some("Imported by CLAUDE.md"));
        assert_eq!(missing.load_reason, None);
        assert_eq!(loaded.body, parse_markdown(&text));
        assert_eq!(
            loaded.source,
            Some(SourceText {
                text,
                language: Some("markdown".into()),
            })
        );
        assert_eq!(missing.title, "missing-glossary.md");
        assert_eq!(missing.state_note.as_deref(), Some("Missing"));
        assert_eq!(missing.notice, None);
        assert_eq!(missing.body, Vec::<Block>::new());
        assert_eq!(missing.source, None);
    }

    #[test]
    fn a_row_the_environment_does_not_have_is_not_found() {
        let demo = demo(Project::Northwind);
        let nowhere = demo.world.root().join("nowhere/x.md");

        for id in [
            "no/such/id".to_string(),
            format!("file:{}", nowhere.display()),
            "file:/etc/hosts".to_string(),
            format!("import:user/claude-md/x:{}", nowhere.display()),
            format!("folder:{}", nowhere.parent().unwrap().display()),
            String::new(),
        ] {
            assert_eq!(demo.error(&id).kind(), ErrorKind::NotFound, "{id:?}");
        }
    }

    #[test]
    fn row_paths_resolve_for_items_files_folders_and_imports_the_environment_knows() {
        let demo = demo(Project::Northwind);
        let skill = demo.id(Source::User, ItemType::Skill, "release-notes");
        let claude_md = demo.id(Source::Project, ItemType::ClaudeMd, "CLAUDE.md");
        let imports = demo.detail(&claude_md).imports;
        let writing_style = demo.profile().join("notes/writing-style.md");
        let skills = demo.world.default_profile().skills_dir();

        for (id, expected) in [
            (skill, demo.skill_folder().join("SKILL.md")),
            (file_id(&writing_style), writing_style.clone()),
            (format!("folder:{}", skills.display()), skills.clone()),
            (
                imports[0].row_id.clone(),
                demo.world.northwind().join("docs/architecture.md"),
            ),
            (
                imports[1].row_id.clone(),
                demo.world.northwind().join("docs/missing-glossary.md"),
            ),
        ] {
            assert_eq!(demo.path(&id).unwrap(), expected, "{id}");
        }
    }

    #[test]
    fn row_paths_of_a_connector_or_of_something_unknown_are_not_found() {
        let demo = demo(Project::Northwind);
        let connector = demo.id(
            Source::Connectors,
            ItemType::McpServer,
            "claude.ai Example Calendar",
        );
        let nowhere = demo.world.root().join("nowhere");
        let home = demo.world.paths().home().to_path_buf();

        for id in [
            connector,
            "folder:/".to_string(),
            format!("folder:{}", home.display()),
            format!("file:{}", home.display()),
            format!("file:{}", nowhere.join("x.md").display()),
            format!("folder:{}", nowhere.display()),
            format!("import:user/claude-md/x:{}", nowhere.join("y.md").display()),
            "nonsense".to_string(),
        ] {
            assert_eq!(
                demo.path(&id).unwrap_err().kind(),
                ErrorKind::NotFound,
                "{id}"
            );
        }
    }

    #[test]
    fn the_display_path_of_a_file_in_a_demo_project_starts_with_a_tilde() {
        let demo = demo(Project::Northwind);
        let architecture = demo.world.northwind().join("docs/architecture.md");

        let detail = demo.detail(&file_id(&architecture));

        assert_eq!(
            detail.display_path,
            Some(tildify(demo.world.paths().home(), &architecture))
        );
        assert_eq!(
            detail.display_path.as_deref(),
            Some("~/Projects/northwind-notes/docs/architecture.md")
        );
    }

    #[test]
    fn every_item_of_the_demo_world_shows_a_path_starting_with_a_tilde() {
        let demo = demo(Project::Acme);
        let ids: Vec<String> = demo.with(|context| {
            context
                .environment
                .items
                .iter()
                .map(|item| item.id.clone())
                .collect()
        });

        for id in ids {
            let detail = demo.detail(&id);
            if let Some(path) = detail.display_path {
                assert!(path.starts_with('~'), "{id}: {path}");
            }
        }
    }
}
