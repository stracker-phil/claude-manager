//! The fact row under an item's lead ("67 every session · 687 in its own context · No issues"), the issues it
//! counts, and the caption above the body. Pure: the item, its scan and the environment's problems go in.

use std::collections::HashSet;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, ContentKind};
use crate::environment::{EnvItem, ItemState};
use crate::list::ADDS_OUTPUT;
use crate::scan::{Item, ItemType, Problem, ProblemKind, hook_adds_context};

/// The fact row: what the item costs, and how many issues it has.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DetailFacts {
    /// `67 every session`, `687 in its own context`, `1.4k every session (+3.4k imported)`, `Adds its output to the
    /// context` (a hook on a context event), or `Not loaded into context` (also for an item that is off).
    pub costs: Vec<String>,
    /// It counts towards the totals (it loads in this environment); the costs show muted otherwise.
    pub counted: bool,
    /// `No issues`, `1 issue`, `3 issues`.
    pub issues: String,
    /// The worst issue's severity; `None` with no issues.
    pub tone: Option<Severity>,
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Error,
    Warning,
    Hint,
}

/// Something wrong with the item or worth a look.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub message: String,
    pub severity: Severity,
    /// The frontmatter key it is about (`description`), or `body`.
    pub field: Option<String>,
    /// Where the body shows it, in the body's UTF-16 offsets (the editor's); missing when it isn't in the body.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<TextRange>>", optional)]
    pub ranges: Vec<TextRange>,
}

impl Issue {
    pub fn new(severity: Severity, field: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity,
            field: field.map(str::to_string),
            ranges: Vec::new(),
        }
    }
}

/// A span of text, in UTF-16 code units as the page's editor counts them.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct TextRange {
    pub from: u32,
    pub to: u32,
}

/// The caption above the body: what the body is, and its tokens.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct BodyCaption {
    /// `Instructions` for what Claude picks by its description (skills, agents, commands), else `Content`.
    pub label: String,
    /// `687 tokens`.
    pub tokens: String,
}

const NOT_LOADED: &str = "Not loaded into context";

pub fn facts(listed: &EnvItem, scanned: &Item, issues: &[Issue]) -> DetailFacts {
    let imported = cost::imports_tokens(&scanned.imports);
    let sides = [
        (listed.cost.every_session, "every session"),
        (
            listed.cost.when_used,
            cost::when_used_words(listed.item_type),
        ),
    ];
    // A context file loads on one side only, its imports with it: the first side that holds them says so.
    let with_imports = (imported > 0)
        .then(|| sides.iter().position(|(tokens, _)| *tokens >= imported))
        .flatten();
    let mut costs: Vec<String> = sides
        .into_iter()
        .enumerate()
        .filter(|(_, (tokens, _))| *tokens > 0)
        .map(|(index, (tokens, words))| {
            if with_imports == Some(index) {
                format!(
                    "{} {words} (+{} imported)",
                    cost::compact(tokens - imported),
                    cost::compact(imported)
                )
            } else {
                format!("{} {words}", cost::compact(tokens))
            }
        })
        .collect();
    if listed.state.is_off() {
        costs = vec![NOT_LOADED.into()];
    } else if listed.item_type == ItemType::Hook
        && listed.state == ItemState::Active
        && hook_adds_context(&listed.slug)
    {
        costs = vec![ADDS_OUTPUT.into()];
    } else if costs.is_empty() {
        costs.push(NOT_LOADED.into());
    }
    DetailFacts {
        costs,
        counted: listed.state == ItemState::Active,
        issues: issue_count(issues.len()),
        tone: issues.iter().map(|issue| issue.severity).min(),
    }
}

fn issue_count(count: usize) -> String {
    match count {
        0 => "No issues".into(),
        1 => "1 issue".into(),
        n => format!("{n} issues"),
    }
}

/// What the app already knows is wrong with the item: the scan's problems with its file or imports, a failed
/// connection.
pub fn issues(scanned: &Item, problems: &[Problem]) -> Vec<Issue> {
    let mut found: Vec<Issue> = problems
        .iter()
        .filter(|problem| {
            problem.item.as_deref() == Some(scanned.id.as_str())
                || (problem.path.is_some() && problem.path == scanned.path)
        })
        .map(|problem| {
            let severity = match problem.kind {
                ProblemKind::BrokenImport | ProblemKind::ConnectorsUnavailable => Severity::Warning,
                ProblemKind::Unreadable
                | ProblemKind::InvalidFrontmatter
                | ProblemKind::InvalidJson => Severity::Error,
            };
            Issue::new(severity, None, problem.message.clone())
        })
        .collect();
    let mut seen = HashSet::new();
    found.retain(|issue| seen.insert(issue.message.clone()));
    found.extend(failed_connection(scanned));
    found
}

/// An MCP server whose connection `claude mcp list` reported as failed.
fn failed_connection(scanned: &Item) -> Option<Issue> {
    let config = scanned.config.as_ref()?;
    let text = |key: &str| config.get(key).and_then(|value| value.as_str());
    (scanned.item_type == ItemType::McpServer && text("health") == Some("failed")).then(|| {
        let message = text("issue")
            .filter(|issue| !issue.is_empty())
            .map_or_else(|| "The connection failed".into(), str::to_string);
        Issue::new(Severity::Warning, None, message)
    })
}

/// The caption of a Markdown body; none without one.
pub fn body_caption(item_type: Option<ItemType>, body: &str) -> Option<BodyCaption> {
    let tokens = cost::estimate(body, ContentKind::Prose);
    (tokens > 0).then(|| BodyCaption {
        label: match item_type {
            Some(ItemType::Skill | ItemType::Agent | ItemType::Command) => "Instructions",
            _ => "Content",
        }
        .into(),
        tokens: format!("{} tokens", cost::compact(tokens)),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::cost::Cost;
    use crate::scan::{Import, ImportState, Source};

    fn scanned(item_type: ItemType, slug: &str) -> Item {
        Item::new(Source::User, item_type, slug, slug.into(), slug.into())
    }

    fn listed(item: &Item, every_session: u32, when_used: u32, state: ItemState) -> EnvItem {
        EnvItem::new(
            item,
            Cost {
                every_session,
                when_used,
            },
            state,
            None,
        )
    }

    fn costs(item_type: ItemType, every_session: u32, when_used: u32) -> Vec<String> {
        let item = scanned(item_type, "x");
        facts(
            &listed(&item, every_session, when_used, ItemState::Active),
            &item,
            &[],
        )
        .costs
    }

    fn with_import(item: Item, chars: usize) -> Item {
        Item {
            imports: vec![Import {
                reference: "docs/a.md".into(),
                path: PathBuf::from("/w/home/.claude/docs/a.md"),
                state: ImportState::Loaded,
                text: "x".repeat(chars),
                imports: Vec::new(),
            }],
            ..item
        }
    }

    fn issue(severity: Severity) -> Issue {
        Issue {
            message: "Something".into(),
            severity,
            field: None,
            ranges: Vec::new(),
        }
    }

    fn problem(
        kind: ProblemKind,
        message: &str,
        path: Option<&str>,
        item: Option<&str>,
    ) -> Problem {
        Problem {
            path: path.map(PathBuf::from),
            kind,
            message: message.into(),
            item: item.map(String::from),
        }
    }

    fn server(config: serde_json::Value) -> Item {
        Item {
            config: Some(config),
            ..scanned(ItemType::McpServer, "docs")
        }
    }

    #[test]
    fn costs_name_each_side_by_the_type_that_loads_it() {
        for (item_type, every_session, when_used, expected) in [
            (
                ItemType::Agent,
                67,
                687,
                vec!["67 every session", "687 in its own context"],
            ),
            (
                ItemType::Skill,
                30,
                1_200,
                vec!["30 every session", "1.2k when used"],
            ),
            (ItemType::Agent, 0, 400, vec!["400 in its own context"]),
            (ItemType::Command, 0, 500, vec!["500 when used"]),
            (ItemType::Rule, 120, 0, vec!["120 every session"]),
            (ItemType::Settings, 0, 0, vec!["Not loaded into context"]),
        ] {
            assert_eq!(
                costs(item_type, every_session, when_used),
                expected,
                "{item_type:?} {every_session} {when_used}"
            );
        }
    }

    #[test]
    fn a_hook_on_a_context_event_adds_its_output_and_one_on_another_event_loads_nothing() {
        for (event, expected) in [
            ("SessionStart", "Adds its output to the context"),
            ("UserPromptSubmit", "Adds its output to the context"),
            ("PostToolUse", "Adds its output to the context"),
            ("SubagentStart", "Adds its output to the context"),
            ("Stop", "Not loaded into context"),
            ("PreToolUse", "Not loaded into context"),
        ] {
            let item = scanned(ItemType::Hook, event);

            let shown = facts(&listed(&item, 0, 0, ItemState::Active), &item, &[]);

            assert_eq!(shown.costs, [expected], "{event}");
        }
    }

    #[test]
    fn a_context_hook_adds_its_output_only_while_it_is_active() {
        for (state, expected) in [
            (ItemState::Active, "Adds its output to the context"),
            (ItemState::Shadowed, "Not loaded into context"),
            (ItemState::NeedsApproval, "Not loaded into context"),
            (ItemState::InactiveStyle, "Not loaded into context"),
        ] {
            let item = scanned(ItemType::Hook, "SessionStart");

            let shown = facts(&listed(&item, 0, 0, state), &item, &[]);

            assert_eq!(shown.costs, [expected], "{state:?}");
        }
    }

    #[test]
    fn an_item_that_is_off_says_it_is_not_loaded_and_does_not_count() {
        for state in [
            ItemState::Unavailable,
            ItemState::Disabled,
            ItemState::PluginDisabled,
        ] {
            for (item_type, slug) in [
                (ItemType::Skill, "release-notes"),
                (ItemType::McpServer, "docs"),
                (ItemType::Hook, "SessionStart"),
            ] {
                let item = scanned(item_type, slug);

                let shown = facts(&listed(&item, 30, 900, state), &item, &[]);

                assert_eq!(shown.costs, ["Not loaded into context"], "{state:?} {slug}");
                assert!(!shown.counted, "{state:?} {slug}");
            }
        }
    }

    #[test]
    fn a_context_file_names_its_imports_on_the_side_it_loads_on() {
        let every_session = with_import(scanned(ItemType::ClaudeMd, "CLAUDE.md"), 360);
        let when_used = with_import(scanned(ItemType::ClaudeMd, "nested"), 360);

        assert_eq!(
            facts(
                &listed(&every_session, 1_420, 0, ItemState::Active),
                &every_session,
                &[]
            )
            .costs,
            ["1.3k every session (+100 imported)"]
        );
        assert_eq!(
            facts(
                &listed(&when_used, 0, 310, ItemState::Active),
                &when_used,
                &[]
            )
            .costs,
            ["210 when used (+100 imported)"]
        );
    }

    #[test]
    fn only_items_that_load_count_towards_the_totals() {
        for (state, counted) in [
            (ItemState::Active, true),
            (ItemState::Shadowed, false),
            (ItemState::NeedsApproval, false),
            (ItemState::InactiveStyle, false),
        ] {
            let item = scanned(ItemType::Rule, "x");

            assert_eq!(
                facts(&listed(&item, 5, 0, state), &item, &[]).counted,
                counted,
                "{state:?}"
            );
        }
    }

    #[test]
    fn issues_are_counted_and_the_worst_severity_is_the_tone() {
        let item = scanned(ItemType::Rule, "x");
        let env = listed(&item, 5, 0, ItemState::Active);

        for (found, text, tone) in [
            (vec![], "No issues", None),
            (vec![issue(Severity::Hint)], "1 issue", Some(Severity::Hint)),
            (
                vec![issue(Severity::Warning), issue(Severity::Error)],
                "2 issues",
                Some(Severity::Error),
            ),
            (
                vec![
                    issue(Severity::Hint),
                    issue(Severity::Warning),
                    issue(Severity::Hint),
                ],
                "3 issues",
                Some(Severity::Warning),
            ),
        ] {
            let shown = facts(&env, &item, &found);

            assert_eq!((shown.issues.as_str(), shown.tone), (text, tone));
        }
    }

    #[test]
    fn problems_of_the_item_by_id_or_path_become_issues_with_their_severity() {
        let item = Item {
            path: Some(PathBuf::from("/w/home/.claude/rules/x.md")),
            ..scanned(ItemType::Rule, "x")
        };
        let problems = [
            problem(
                ProblemKind::BrokenImport,
                "docs/missing.md is missing",
                Some("/w/home/.claude/rules/x.md"),
                None,
            ),
            problem(
                ProblemKind::InvalidFrontmatter,
                "Bad frontmatter",
                None,
                Some("user/rule/x"),
            ),
            problem(
                ProblemKind::BrokenImport,
                "Another file's import",
                Some("/w/home/.claude/rules/y.md"),
                None,
            ),
            problem(
                ProblemKind::ConnectorsUnavailable,
                "Connectors are off",
                None,
                None,
            ),
        ];

        assert_eq!(
            issues(&item, &problems),
            [
                Issue {
                    message: "docs/missing.md is missing".into(),
                    severity: Severity::Warning,
                    field: None,
                    ranges: Vec::new(),
                },
                Issue {
                    message: "Bad frontmatter".into(),
                    severity: Severity::Error,
                    field: None,
                    ranges: Vec::new(),
                },
            ]
        );
    }

    #[test]
    fn unreadable_and_invalid_json_problems_are_errors_and_repeated_messages_are_dropped() {
        let item = Item {
            path: Some(PathBuf::from("/w/home/.claude/settings.json")),
            ..scanned(ItemType::Settings, "settings.json")
        };
        let at = Some("/w/home/.claude/settings.json");
        let problems = [
            problem(ProblemKind::InvalidJson, "Not valid JSON", at, None),
            problem(ProblemKind::Unreadable, "Can't read it", at, None),
            problem(ProblemKind::InvalidJson, "Not valid JSON", at, None),
        ];

        let found = issues(&item, &problems);

        assert_eq!(
            found
                .iter()
                .map(|found| (found.message.as_str(), found.severity))
                .collect::<Vec<_>>(),
            [
                ("Not valid JSON", Severity::Error),
                ("Can't read it", Severity::Error),
            ]
        );
    }

    #[test]
    fn a_failed_connection_is_a_warning_with_its_issue_text_or_a_default() {
        for (config, message) in [
            (
                json!({ "health": "failed", "issue": "Connection refused" }),
                "Connection refused",
            ),
            (json!({ "health": "failed" }), "The connection failed"),
            (
                json!({ "health": "failed", "issue": "" }),
                "The connection failed",
            ),
        ] {
            assert_eq!(
                issues(&server(config.clone()), &[]),
                [Issue {
                    message: message.into(),
                    severity: Severity::Warning,
                    field: None,
                    ranges: Vec::new(),
                }],
                "{config}"
            );
        }
    }

    #[test]
    fn a_connection_that_works_or_a_failed_health_on_another_type_is_no_issue() {
        let other = Item {
            config: Some(json!({ "health": "failed" })),
            ..scanned(ItemType::Hook, "Stop")
        };

        assert_eq!(
            issues(&server(json!({ "health": "connected" })), &[]),
            Vec::<Issue>::new()
        );
        assert_eq!(
            issues(&server(json!({ "command": "node" })), &[]),
            Vec::<Issue>::new()
        );
        assert_eq!(issues(&other, &[]), Vec::<Issue>::new());
        assert_eq!(
            issues(&scanned(ItemType::McpServer, "bare"), &[]),
            Vec::<Issue>::new()
        );
    }

    #[test]
    fn the_caption_says_instructions_for_what_claude_picks_and_content_for_the_rest() {
        let body = "x".repeat(36);

        for (item_type, label) in [
            (Some(ItemType::Skill), "Instructions"),
            (Some(ItemType::Agent), "Instructions"),
            (Some(ItemType::Command), "Instructions"),
            (Some(ItemType::Rule), "Content"),
            (Some(ItemType::ClaudeMd), "Content"),
            (None, "Content"),
        ] {
            assert_eq!(
                body_caption(item_type, &body),
                Some(BodyCaption {
                    label: label.into(),
                    tokens: "10 tokens".into(),
                }),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn a_blank_body_has_no_caption() {
        for body in ["", "  \n\t"] {
            assert_eq!(body_caption(Some(ItemType::Skill), body), None, "{body:?}");
        }
    }

    #[test]
    fn facts_issues_and_captions_serialize_with_the_names_the_page_reads() {
        let item = scanned(ItemType::Rule, "x");
        let shown = facts(
            &listed(&item, 5, 0, ItemState::Active),
            &item,
            &[issue(Severity::Hint)],
        );

        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!({
                "costs": ["5 every session"],
                "counted": true,
                "issues": "1 issue",
                "tone": "hint",
            })
        );
        assert_eq!(
            serde_json::to_value(Issue {
                field: Some("model".into()),
                ..issue(Severity::Error)
            })
            .unwrap(),
            json!({ "message": "Something", "severity": "error", "field": "model" })
        );
        assert_eq!(
            serde_json::to_value(body_caption(None, &"x".repeat(36)).unwrap()).unwrap(),
            json!({ "label": "Content", "tokens": "10 tokens" })
        );
    }
}
