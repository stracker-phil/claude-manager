//! "Worth a look": what in an environment deserves attention, most urgent first. Each insight links to the rows it
//! is about, so a click selects them.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Link;
use crate::cost;
use crate::environment::profiles::tildify;
use crate::environment::{EnvItem, Environment};
use crate::list::{Places, adds_output, file_id};
use crate::scan::{ItemType, Problem, Scan, TypeInfo, type_info};

/// A file that loads into every session from this size on is worth a look.
pub const LARGE_FILE_TOKENS: u32 = 2_000;
/// Claude reads every skill's, agent's and command's description in every session; longer ones are worth a look.
pub const LONG_DESCRIPTION_CHARS: usize = 500;
/// Memory notes unchanged for longer are stale.
pub const STALE_AFTER_DAYS: i64 = 60;
/// The problems listed one by one; more are summed up in the last.
pub const MAX_PROBLEMS: usize = 5;
/// The rows an insight links to at most.
const MAX_LINKS: usize = 5;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Types whose description Claude reads in every session to decide when to use them.
const DESCRIBED_TYPES: [ItemType; 3] = [ItemType::Skill, ItemType::Agent, ItemType::Command];

/// How urgent an insight is; insights are listed in this order.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum InsightTone {
    Attention,
    Info,
    Fine,
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum InsightKind {
    /// The every-session total is above the threshold of Settings → Claude Code.
    OverWarning,
    /// A file that couldn't be read, parsed or imported.
    Problem,
    LargestFile,
    /// Descriptions of one type: too long, or all fine.
    Descriptions,
    /// An item defined in several sources; one wins.
    Duplicate,
    HeavyImport,
    StaleMemory,
    /// Active hooks on context events: what they print is added to the context.
    ContextHooks,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    /// Stable across reads: the kind and what it is about.
    pub key: String,
    pub kind: InsightKind,
    pub tone: InsightTone,
    pub text: String,
    /// The rows it is about.
    pub links: Vec<Link>,
}

/// What `insights` reads besides the environment.
pub struct InsightContext<'a> {
    pub scan: &'a Scan,
    pub home: &'a Path,
    /// Milliseconds since the epoch.
    pub now: i64,
}

/// Every insight of `environment`, attention first; within a tone in the order of the kinds.
pub fn insights(environment: &Environment, context: &InsightContext) -> Vec<Insight> {
    let mut found = Vec::new();
    found.extend(over_warning(environment));
    found.extend(problems(environment, context));
    found.extend(largest_file(environment));
    found.extend(descriptions(environment));
    found.extend(duplicates(environment));
    found.extend(super::imports::heavy_imports(
        environment,
        &context.scan.by_id(),
    ));
    found.extend(stale_memory(environment, context.now));
    found.extend(context_hooks(environment));
    found.sort_by_key(|insight| insight.tone);
    found
}

/// Plural for counts: `1 skill`, `3 skills`.
fn count(n: usize, singular: &str, plural: &str) -> String {
    format!("{n} {}", agree(n, singular, plural))
}

/// The word that agrees with a count of `n`: `has` or `have`.
fn agree<'a>(n: usize, singular: &'a str, plural: &'a str) -> &'a str {
    if n == 1 { singular } else { plural }
}

fn over_warning(environment: &Environment) -> Option<Insight> {
    let totals = &environment.totals;
    totals.warning.then(|| Insight {
        key: "over-warning".into(),
        kind: InsightKind::OverWarning,
        tone: InsightTone::Attention,
        text: format!(
            "Every session loads more than {} tokens, the threshold set in Settings.",
            cost::compact(totals.warn_above),
        ),
        links: Vec::new(),
    })
}

fn problems(environment: &Environment, context: &InsightContext) -> Vec<Insight> {
    let found = &environment.problems;
    let mut insights: Vec<Insight> = found
        .iter()
        .take(MAX_PROBLEMS)
        .enumerate()
        .map(|(index, problem)| Insight {
            key: format!("problem:{index}"),
            kind: InsightKind::Problem,
            tone: InsightTone::Attention,
            text: problem.message.clone(),
            links: problem_link(environment, problem, context.home)
                .into_iter()
                .collect(),
        })
        .collect();
    if found.len() > MAX_PROBLEMS
        && let Some(last) = insights.last_mut()
    {
        last.text = format!("{} ({} more)", last.text, found.len() - MAX_PROBLEMS);
    }
    insights
}

/// The item a problem belongs to, else its file (a row of Files mode only).
fn problem_link(environment: &Environment, problem: &Problem, home: &Path) -> Option<Link> {
    let path = problem.path.as_deref()?;
    let label = tildify(home, path);
    let item = problem
        .item
        .as_deref()
        .and_then(|id| environment.items.iter().find(|item| item.id == id));
    Some(match item {
        Some(item) => Link {
            label,
            ..Link::for_item(item)
        },
        None => Link {
            label,
            detail: String::new(),
            places: Places {
                file: Some(file_id(path)),
                ..Places::default()
            },
        },
    })
}

/// CLAUDE.md files, rules, the memory index and the output style: files that load whole.
pub(super) fn is_file_loaded_whole(item: &EnvItem) -> bool {
    matches!(
        item.item_type,
        ItemType::ClaudeMd | ItemType::Rule | ItemType::MemoryNote | ItemType::OutputStyle
    )
}

fn largest_file(environment: &Environment) -> Option<Insight> {
    let largest = environment
        .items
        .iter()
        .filter(|item| item.loads_every_session() && is_file_loaded_whole(item))
        .max_by_key(|item| item.cost.every_session)?;
    (largest.cost.every_session >= LARGE_FILE_TOKENS).then(|| Insight {
        key: format!("largest:{}", largest.id),
        kind: InsightKind::LargestFile,
        tone: InsightTone::Attention,
        text: format!(
            "{} ({}) takes {} tokens in every session, more than any other file.",
            largest.name,
            largest.source_label,
            cost::format_tokens(largest.cost.every_session),
        ),
        links: vec![Link::for_item(largest)],
    })
}

fn description_chars(item: &EnvItem) -> usize {
    item.description.chars().count()
}

/// Per type: the items with too long descriptions, or that all are fine with the longest named.
fn descriptions(environment: &Environment) -> Vec<Insight> {
    DESCRIBED_TYPES
        .iter()
        .filter_map(|item_type| description_insight(environment, *item_type))
        .collect()
}

fn description_insight(environment: &Environment, item_type: ItemType) -> Option<Insight> {
    let described: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| {
            item.item_type == item_type
                && item.loads_every_session()
                && !item.description.trim().is_empty()
        })
        .collect();
    let longest = *described
        .iter()
        .max_by_key(|item| description_chars(item))?;
    let info = type_info(item_type);
    let mut too_long: Vec<&EnvItem> = described
        .into_iter()
        .filter(|item| description_chars(item) > LONG_DESCRIPTION_CHARS)
        .collect();
    too_long.sort_by_key(|item| std::cmp::Reverse(description_chars(item)));
    let key = format!("descriptions:{}", info.id);
    Some(if too_long.is_empty() {
        fine_descriptions(key, info, longest)
    } else {
        too_long_descriptions(key, info, &too_long)
    })
}

fn fine_descriptions(key: String, info: &TypeInfo, longest: &EnvItem) -> Insight {
    Insight {
        key,
        kind: InsightKind::Descriptions,
        tone: InsightTone::Fine,
        text: format!(
            "{} descriptions are short enough. {} has the longest ({} tokens).",
            info.label,
            longest.name,
            cost::format_tokens(longest.cost.every_session),
        ),
        links: vec![Link::for_item(longest)],
    }
}

fn too_long_descriptions(key: String, info: &TypeInfo, too_long: &[&EnvItem]) -> Insight {
    let n = too_long.len();
    Insight {
        key,
        kind: InsightKind::Descriptions,
        tone: InsightTone::Attention,
        text: format!(
            "{} {} a description longer than {LONG_DESCRIPTION_CHARS} characters. Claude reads it in every session.",
            count(n, &info.label.to_lowercase(), info.noun_plural),
            agree(n, "has", "have"),
        ),
        links: too_long
            .iter()
            .take(MAX_LINKS)
            .map(|item| Link::for_item(item))
            .collect(),
    }
}

/// One insight per item that wins over others of the same name.
fn duplicates(environment: &Environment) -> Vec<Insight> {
    let mut winners: Vec<&str> = Vec::new();
    let mut losers: HashMap<&str, Vec<&EnvItem>> = HashMap::new();
    for item in &environment.items {
        if let Some(winner) = item.shadowed_by.as_deref() {
            if !losers.contains_key(winner) {
                winners.push(winner);
            }
            losers.entry(winner).or_default().push(item);
        }
    }
    winners
        .into_iter()
        .filter_map(|id| {
            let winner = environment.items.iter().find(|item| item.id == id)?;
            let shadowed = &losers[id];
            let mut links = vec![Link::for_item(winner)];
            links.extend(shadowed.iter().map(|item| Link::for_item(item)));
            links.truncate(MAX_LINKS);
            Some(Insight {
                key: format!("duplicate:{id}"),
                kind: InsightKind::Duplicate,
                tone: InsightTone::Info,
                text: format!(
                    "{} is defined in {} places. The {} one wins.",
                    winner.name,
                    shadowed.len() + 1,
                    winner.source_label,
                ),
                links,
            })
        })
        .collect()
}

fn stale_memory(environment: &Environment, now: i64) -> Option<Insight> {
    let cutoff = now - STALE_AFTER_DAYS * DAY_MS;
    let mut stale: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| item.item_type == ItemType::MemoryNote)
        .filter(|item| item.modified.is_some_and(|modified| modified < cutoff))
        .collect();
    if stale.is_empty() {
        return None;
    }
    stale.sort_by_key(|item| item.modified);
    Some(Insight {
        key: "stale-memory".into(),
        kind: InsightKind::StaleMemory,
        tone: InsightTone::Info,
        text: format!(
            "{} {} changed in {STALE_AFTER_DAYS} days.",
            count(stale.len(), "memory note", "memory notes"),
            agree(stale.len(), "hasn’t", "haven’t"),
        ),
        links: stale
            .iter()
            .take(MAX_LINKS)
            .map(|item| Link::for_item(item))
            .collect(),
    })
}

/// The active hooks whose output Claude Code adds to the context; their cost isn't in the totals.
fn context_hooks(environment: &Environment) -> Option<Insight> {
    let hooks: Vec<&EnvItem> = environment
        .items
        .iter()
        .filter(|item| adds_output(item))
        .collect();
    if hooks.is_empty() {
        return None;
    }
    Some(Insight {
        key: "context-hooks".into(),
        kind: InsightKind::ContextHooks,
        tone: InsightTone::Info,
        text: format!(
            "{} {} output to every session. What {} isn’t in the estimate.",
            count(hooks.len(), "hook", "hooks"),
            agree(hooks.len(), "adds its", "add their"),
            agree(hooks.len(), "it prints", "they print"),
        ),
        links: hooks
            .iter()
            .take(MAX_LINKS)
            .map(|item| Link::for_item(item))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{Budget, Cost, WARNING_TOKENS};
    use crate::environment::{ItemState, Measure, ProfileInfo};
    use crate::list::item_places;
    use crate::scan::{Import, ImportState, Item, ProblemKind, Source};

    const HOME: &str = "/w/home";
    const NOW: i64 = 1_800_000_000_000;
    const LONG: &str = "Claude reads it in every session.";

    type Spec = (Item, Cost, ItemState, Option<&'static str>);
    type World = (Environment, Scan);

    fn item(source: Source, item_type: ItemType, slug: &str, name: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), name.into())
    }

    fn at(item: Item, path: &str) -> Item {
        Item {
            path: Some(PathBuf::from(path)),
            ..item
        }
    }

    fn described(item: Item, chars: usize) -> Item {
        Item {
            description: "d".repeat(chars),
            ..item
        }
    }

    fn modified(item: Item, at: i64) -> Item {
        Item {
            modified: Some(at),
            ..item
        }
    }

    fn active(item: Item, every_session: u32) -> Spec {
        (
            item,
            Cost::every_session(every_session),
            ItemState::Active,
            None,
        )
    }

    fn not_loading(item: Item, every_session: u32, state: ItemState) -> Spec {
        (item, Cost::every_session(every_session), state, None)
    }

    fn shadowed_by(item: Item, winner: &'static str) -> Spec {
        (item, Cost::default(), ItemState::Shadowed, Some(winner))
    }

    fn world(specs: Vec<Spec>) -> World {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let items: Vec<EnvItem> = specs
            .iter()
            .map(|(item, cost, state, by)| {
                EnvItem::new(item, *cost, *state, (*by).map(String::from))
            })
            .collect();
        let totals = cost::totals(
            specs
                .iter()
                .filter(|spec| spec.2 == ItemState::Active)
                .map(|spec| (spec.0.item_type, spec.1)),
            0,
        );
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            items,
            problems: Vec::new(),
            totals,
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: Measure::new(None, None, &Budget::from(0)),
        };
        let scan = Scan {
            items: specs.into_iter().map(|spec| spec.0).collect(),
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        };
        (environment, scan)
    }

    fn problem(path: Option<&str>, message: &str, item: Option<&str>) -> Problem {
        Problem {
            path: path.map(PathBuf::from),
            kind: ProblemKind::InvalidFrontmatter,
            message: message.into(),
            item: item.map(String::from),
        }
    }

    fn with_problems(mut world: World, problems: Vec<Problem>) -> World {
        world.0.problems = problems.clone();
        world.1.problems = problems;
        world
    }

    fn run(world: &World) -> Vec<Insight> {
        insights(
            &world.0,
            &InsightContext {
                scan: &world.1,
                home: Path::new(HOME),
                now: NOW,
            },
        )
    }

    fn of_kind(world: &World, kind: InsightKind) -> Vec<Insight> {
        run(world)
            .into_iter()
            .filter(|insight| insight.kind == kind)
            .collect()
    }

    fn targets(insight: &Insight) -> Vec<&str> {
        insight
            .links
            .iter()
            .map(|link| link.places.item.as_deref().unwrap_or_default())
            .collect()
    }

    fn import(reference: &str, tokens: usize, imports: Vec<Import>) -> Import {
        Import {
            reference: reference.into(),
            path: PathBuf::from("/w/home/.claude").join(reference),
            state: ImportState::Loaded,
            text: "x".repeat(tokens * 18 / 5),
            imports,
        }
    }

    fn claude_md(imports: Vec<Import>) -> Item {
        Item {
            imports,
            ..at(
                item(Source::User, ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md"),
                "/w/home/.claude/CLAUDE.md",
            )
        }
    }

    const CLAUDE_MD: &str = "user/claude-md/CLAUDE.md";

    #[test]
    fn the_every_session_total_warns_only_above_the_warning_threshold() {
        for (tokens, warns) in [(WARNING_TOKENS, false), (WARNING_TOKENS + 1, true)] {
            let world = world(vec![active(
                item(Source::User, ItemType::McpServer, "db", "db"),
                tokens,
            )]);

            let found = of_kind(&world, InsightKind::OverWarning);

            let expected = if warns {
                vec![Insight {
                    key: "over-warning".into(),
                    kind: InsightKind::OverWarning,
                    tone: InsightTone::Attention,
                    text:
                        "Every session loads more than 30k tokens, the threshold set in Settings."
                            .into(),
                    links: Vec::new(),
                }]
            } else {
                Vec::new()
            };
            assert_eq!(found, expected, "{tokens}");
        }
    }

    #[test]
    fn the_over_warning_text_names_the_threshold_of_the_budget() {
        let mut world = world(vec![active(
            item(Source::User, ItemType::McpServer, "db", "db"),
            2_501,
        )]);
        world.0.totals = world.0.totals.clone().within(
            &Budget {
                warn_above: 2_500,
                ..Budget::from(0)
            },
            200_000,
        );

        let found = of_kind(&world, InsightKind::OverWarning);

        assert_eq!(
            found
                .iter()
                .map(|insight| insight.text.as_str())
                .collect::<Vec<_>>(),
            ["Every session loads more than 2.5k tokens, the threshold set in Settings."]
        );
    }

    #[test]
    fn a_problem_links_to_its_item_else_to_its_file_and_a_connector_problem_has_no_link() {
        let skill = at(
            item(Source::User, ItemType::Skill, "sql", "Sql helper"),
            "/w/home/.claude/skills/sql/SKILL.md",
        );
        let skill_id = skill.id.clone();
        let world = with_problems(
            world(vec![active(skill, 0)]),
            vec![
                problem(
                    Some("/w/home/.claude/skills/sql/SKILL.md"),
                    "Invalid YAML",
                    Some(&skill_id),
                ),
                problem(Some("/w/home/.claude/CLAUDE.md"), "Can't read it", None),
                problem(
                    Some("/w/home/.claude/rules/a.md"),
                    "Gone",
                    Some("user/rule/gone"),
                ),
                problem(None, "claude mcp list timed out", None),
            ],
        );

        let found = of_kind(&world, InsightKind::Problem);

        assert_eq!(
            found
                .iter()
                .map(|insight| (insight.key.as_str(), insight.tone, insight.text.as_str()))
                .collect::<Vec<_>>(),
            [
                ("problem:0", InsightTone::Attention, "Invalid YAML"),
                ("problem:1", InsightTone::Attention, "Can't read it"),
                ("problem:2", InsightTone::Attention, "Gone"),
                (
                    "problem:3",
                    InsightTone::Attention,
                    "claude mcp list timed out"
                ),
            ]
        );
        assert_eq!(
            found[0].links,
            vec![Link {
                label: "~/.claude/skills/sql/SKILL.md".into(),
                detail: "User".into(),
                places: item_places(&world.0.items[0]),
            }]
        );
        for (index, file) in [
            (1, "/w/home/.claude/CLAUDE.md"),
            (2, "/w/home/.claude/rules/a.md"),
        ] {
            assert_eq!(
                found[index].links,
                vec![Link {
                    label: tildify(Path::new(HOME), Path::new(file)),
                    detail: String::new(),
                    places: Places {
                        file: Some(format!("file:{file}")),
                        ..Places::default()
                    },
                }],
                "{file}"
            );
        }
        assert_eq!(found[3].links, Vec::new());
    }

    #[test]
    fn problems_are_listed_one_each_up_to_five_and_the_rest_are_summed_up_in_the_last() {
        for (count, last) in [
            (1, "Problem 0"),
            (5, "Problem 4"),
            (6, "Problem 4 (1 more)"),
            (8, "Problem 4 (3 more)"),
        ] {
            let problems = (0..count)
                .map(|i| problem(None, &format!("Problem {i}"), None))
                .collect();
            let world = with_problems(world(Vec::new()), problems);

            let found = of_kind(&world, InsightKind::Problem);

            assert_eq!(found.len(), count.min(MAX_PROBLEMS), "{count}");
            assert_eq!(found.last().unwrap().text, last, "{count}");
            assert_eq!(found[0].text, "Problem 0", "{count}");
        }
    }

    #[test]
    fn the_largest_file_that_loads_every_session_is_named_from_2000_tokens() {
        let rule = |slug: &str, name: &str| item(Source::User, ItemType::Rule, slug, name);
        let big = world(vec![
            not_loading(rule("lost", "Lost"), 9_000, ItemState::Shadowed),
            active(item(Source::User, ItemType::Skill, "s", "Skill"), 9_000),
            active(rule("small", "Small"), LARGE_FILE_TOKENS - 1),
            active(rule("big", "Big"), LARGE_FILE_TOKENS),
        ]);
        let small = world(vec![active(rule("small", "Small"), LARGE_FILE_TOKENS - 1)]);

        assert_eq!(
            of_kind(&big, InsightKind::LargestFile),
            vec![Insight {
                key: "largest:user/rule/big".into(),
                kind: InsightKind::LargestFile,
                tone: InsightTone::Attention,
                text: "Big (User) takes ≈ 2k tokens in every session, more than any other file."
                    .into(),
                links: vec![Link::for_item(&big.0.items[3])],
            }]
        );
        assert_eq!(of_kind(&small, InsightKind::LargestFile), Vec::new());
    }

    #[test]
    fn descriptions_within_the_limit_are_fine_and_the_longest_is_named() {
        let skill = |slug: &str, name: &str, chars: usize| {
            active(
                described(item(Source::User, ItemType::Skill, slug, name), chars),
                10,
            )
        };
        let world = world(vec![
            skill("alpha", "Alpha", 100),
            skill("beta", "Beta", LONG_DESCRIPTION_CHARS),
        ]);

        let found = of_kind(&world, InsightKind::Descriptions);

        assert_eq!(
            found,
            vec![Insight {
                key: "descriptions:skill".into(),
                kind: InsightKind::Descriptions,
                tone: InsightTone::Fine,
                text: "Skill descriptions are short enough. Beta has the longest (≈ 10 tokens)."
                    .into(),
                links: vec![Link::for_item(&world.0.items[1])],
            }]
        );
    }

    #[test]
    fn descriptions_over_the_limit_are_listed_longest_first() {
        let skill = |slug: &str, name: &str, chars: usize| {
            active(
                described(item(Source::User, ItemType::Skill, slug, name), chars),
                10,
            )
        };
        let world = world(vec![
            skill("a", "A", LONG_DESCRIPTION_CHARS + 1),
            skill("b", "B", LONG_DESCRIPTION_CHARS + 100),
            skill("c", "C", LONG_DESCRIPTION_CHARS),
        ]);

        let found = of_kind(&world, InsightKind::Descriptions);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "descriptions:skill");
        assert_eq!(found[0].tone, InsightTone::Attention);
        assert_eq!(
            found[0].text,
            format!("2 skills have a description longer than 500 characters. {LONG}")
        );
        assert_eq!(targets(&found[0]), ["user/skill/b", "user/skill/a"]);
    }

    #[test]
    fn each_described_type_gets_its_own_insight_with_its_own_name() {
        for (item_type, key, noun) in [
            (ItemType::Skill, "descriptions:skill", "skill"),
            (ItemType::Agent, "descriptions:agent", "agent"),
            (ItemType::Command, "descriptions:command", "command"),
        ] {
            let world = world(vec![active(
                described(item(Source::User, item_type, "x", "X"), 501),
                10,
            )]);

            let found = of_kind(&world, InsightKind::Descriptions);

            assert_eq!(found.len(), 1, "{key}");
            assert_eq!(found[0].key, key);
            assert_eq!(
                found[0].text,
                format!("1 {noun} has a description longer than 500 characters. {LONG}"),
                "{key}"
            );
        }
    }

    #[test]
    fn descriptions_count_characters_not_bytes() {
        for (chars, tone) in [
            (LONG_DESCRIPTION_CHARS, InsightTone::Fine),
            (LONG_DESCRIPTION_CHARS + 1, InsightTone::Attention),
        ] {
            let mut skill = item(Source::User, ItemType::Skill, "x", "X");
            skill.description = "é".repeat(chars);
            let world = world(vec![active(skill, 10)]);

            let found = of_kind(&world, InsightKind::Descriptions);

            assert_eq!(found[0].tone, tone, "{chars}");
        }
    }

    #[test]
    fn items_that_do_not_load_or_have_no_description_leave_no_descriptions_insight() {
        let skill = |slug: &str| described(item(Source::User, ItemType::Skill, slug, slug), 900);
        let mut blank = item(Source::User, ItemType::Skill, "blank", "blank");
        blank.description = "  \n ".into();
        let world = world(vec![
            active(skill("manual-only"), 0),
            not_loading(skill("lost"), 10, ItemState::Shadowed),
            active(blank, 10),
        ]);

        assert_eq!(of_kind(&world, InsightKind::Descriptions), Vec::new());
    }

    #[test]
    fn at_most_five_rows_are_linked_while_the_text_counts_them_all() {
        let skills = (0..7)
            .map(|i| {
                active(
                    described(
                        item(Source::User, ItemType::Skill, &format!("s{i}"), "S"),
                        600 + i,
                    ),
                    10,
                )
            })
            .collect();
        let world = world(skills);

        let found = of_kind(&world, InsightKind::Descriptions);

        assert_eq!(
            found[0].text,
            format!("7 skills have a description longer than 500 characters. {LONG}")
        );
        assert_eq!(
            targets(&found[0]),
            [
                "user/skill/s6",
                "user/skill/s5",
                "user/skill/s4",
                "user/skill/s3",
                "user/skill/s2"
            ]
        );
    }

    #[test]
    fn an_item_defined_in_several_sources_is_one_insight_with_the_winner_linked_first() {
        let release = |source: Source| item(source, ItemType::Skill, "release", "Release");
        let world = world(vec![
            shadowed_by(release(Source::User), "project/skill/release"),
            active(release(Source::Project), 0),
            shadowed_by(release(Source::Synced), "project/skill/release"),
        ]);

        let found = of_kind(&world, InsightKind::Duplicate);

        assert_eq!(
            found,
            vec![Insight {
                key: "duplicate:project/skill/release".into(),
                kind: InsightKind::Duplicate,
                tone: InsightTone::Info,
                text: "Release is defined in 3 places. The Project one wins.".into(),
                links: vec![
                    Link::for_item(&world.0.items[1]),
                    Link::for_item(&world.0.items[0]),
                    Link::for_item(&world.0.items[2]),
                ],
            }]
        );
    }

    #[test]
    fn duplicates_are_ordered_by_their_first_loser_and_a_missing_winner_is_skipped() {
        let rule = |slug: &str| item(Source::User, ItemType::Agent, slug, slug);
        let world = world(vec![
            shadowed_by(rule("a-lost"), "project/agent/second"),
            shadowed_by(rule("b-lost"), "project/agent/first"),
            shadowed_by(rule("c-lost"), "project/agent/gone"),
            active(item(Source::Project, ItemType::Agent, "first", "first"), 0),
            active(
                item(Source::Project, ItemType::Agent, "second", "second"),
                0,
            ),
        ]);

        let found = of_kind(&world, InsightKind::Duplicate);

        assert_eq!(
            found
                .iter()
                .map(|insight| insight.key.as_str())
                .collect::<Vec<_>>(),
            [
                "duplicate:project/agent/second",
                "duplicate:project/agent/first"
            ]
        );
    }

    #[test]
    fn a_duplicate_links_at_most_five_rows_and_counts_every_place() {
        let mut specs = vec![active(
            item(Source::Project, ItemType::Skill, "win", "Win"),
            0,
        )];
        for i in 0..6 {
            specs.push(shadowed_by(
                item(Source::User, ItemType::Skill, &format!("l{i}"), "Win"),
                "project/skill/win",
            ));
        }
        let world = world(specs);

        let found = of_kind(&world, InsightKind::Duplicate);

        assert_eq!(
            found[0].text,
            "Win is defined in 7 places. The Project one wins."
        );
        assert_eq!(
            targets(&found[0]),
            [
                "project/skill/win",
                "user/skill/l0",
                "user/skill/l1",
                "user/skill/l2",
                "user/skill/l3"
            ]
        );
    }

    #[test]
    fn an_import_is_heavy_from_500_tokens() {
        for (tokens, heavy) in [(495, false), (500, true)] {
            let world = world(vec![active(
                claude_md(vec![import("docs/big.md", tokens, Vec::new())]),
                100,
            )]);

            let found = of_kind(&world, InsightKind::HeavyImport);

            assert_eq!(found.len(), usize::from(heavy), "{tokens}");
        }
    }

    #[test]
    fn a_heavy_import_names_its_parent_and_links_to_the_import_row_and_its_file() {
        let world = world(vec![active(
            claude_md(vec![import("docs/big.md", 500, Vec::new())]),
            100,
        )]);
        let row = format!("import:{CLAUDE_MD}:/w/home/.claude/docs/big.md");

        let found = of_kind(&world, InsightKind::HeavyImport);

        assert_eq!(
            found,
            vec![Insight {
                key: format!("import:{row}"),
                kind: InsightKind::HeavyImport,
                tone: InsightTone::Info,
                text: "CLAUDE.md imports docs/big.md (≈ 500 tokens). It loads in every session."
                    .into(),
                links: vec![Link {
                    label: "docs/big.md".into(),
                    detail: "CLAUDE.md".into(),
                    places: Places {
                        sources: Some("user".into()),
                        types: Some("claude-md".into()),
                        files: Some("user".into()),
                        item: Some(row),
                        file: Some("file:/w/home/.claude/docs/big.md".into()),
                    },
                }],
            }]
        );
    }

    #[test]
    fn an_imports_size_counts_the_files_it_imports_in_turn() {
        let world = world(vec![active(
            claude_md(vec![import(
                "docs/a.md",
                250,
                vec![import("docs/b.md", 280, Vec::new())],
            )]),
            100,
        )]);

        let found = of_kind(&world, InsightKind::HeavyImport);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].text,
            "CLAUDE.md imports docs/a.md (≈ 530 tokens). It loads in every session."
        );
    }

    #[test]
    fn a_nested_import_is_a_row_below_its_parent_import() {
        let world = world(vec![active(
            claude_md(vec![import(
                "docs/a.md",
                5,
                vec![import("docs/b.md", 500, Vec::new())],
            )]),
            100,
        )]);
        let parent_row = format!("import:{CLAUDE_MD}:/w/home/.claude/docs/a.md");

        let found = of_kind(&world, InsightKind::HeavyImport);

        assert_eq!(targets(&found[0]), [parent_row.clone()]);
        assert_eq!(
            targets(&found[1]),
            [format!("import:{parent_row}:/w/home/.claude/docs/b.md")]
        );
        assert_eq!(
            found[1].key,
            format!("import:import:{parent_row}:/w/home/.claude/docs/b.md")
        );
    }

    #[test]
    fn only_the_two_heaviest_imports_are_shown_heaviest_first() {
        let world = world(vec![active(
            claude_md(vec![
                import("docs/small.md", 500, Vec::new()),
                import("docs/big.md", 1_000, Vec::new()),
                import("docs/mid.md", 750, Vec::new()),
            ]),
            100,
        )]);

        let found = of_kind(&world, InsightKind::HeavyImport);

        assert_eq!(
            found
                .iter()
                .map(|insight| insight.links[0].label.as_str())
                .collect::<Vec<_>>(),
            ["docs/big.md", "docs/mid.md"]
        );
    }

    #[test]
    fn imports_that_do_not_load_or_hang_below_other_types_are_not_counted() {
        let mut missing = import("docs/missing.md", 1_000, Vec::new());
        missing.state = ImportState::Missing;
        let heavy = || vec![import("docs/big.md", 1_000, Vec::new())];
        let skill = Item {
            imports: heavy(),
            ..item(Source::User, ItemType::Skill, "s", "S")
        };
        let world = world(vec![
            active(claude_md(vec![missing]), 100),
            not_loading(
                Item {
                    imports: heavy(),
                    ..item(Source::User, ItemType::Rule, "lost", "Lost")
                },
                100,
                ItemState::Shadowed,
            ),
            active(
                Item {
                    imports: heavy(),
                    ..item(Source::User, ItemType::Rule, "when-used", "When used")
                },
                0,
            ),
            active(skill, 10),
        ]);

        assert_eq!(of_kind(&world, InsightKind::HeavyImport), Vec::new());
    }

    #[test]
    fn memory_notes_unchanged_for_over_sixty_days_are_stale_oldest_first() {
        let day = DAY_MS;
        let note = |slug: &str, age: Option<i64>| {
            let note = item(Source::Memory, ItemType::MemoryNote, slug, slug);
            match age {
                Some(days) => modified(note, NOW - days * day),
                None => note,
            }
        };
        let world = world(vec![
            active(note("recent", Some(10)), 0),
            active(note("stale-61", Some(61)), 0),
            active(note("exactly-60", Some(60)), 0),
            active(note("unknown", None), 0),
            active(note("stale-90", Some(90)), 0),
            active(
                modified(
                    item(Source::User, ItemType::Rule, "old", "old"),
                    NOW - 400 * day,
                ),
                0,
            ),
        ]);

        let found = of_kind(&world, InsightKind::StaleMemory);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].key, "stale-memory");
        assert_eq!(found[0].tone, InsightTone::Info);
        assert_eq!(found[0].text, "2 memory notes haven’t changed in 60 days.");
        assert_eq!(
            targets(&found[0]),
            ["memory/memory/stale-90", "memory/memory/stale-61"]
        );
    }

    #[test]
    fn one_stale_note_reads_in_the_singular_and_no_stale_note_leaves_no_insight() {
        let old = world(vec![active(
            modified(
                item(Source::Memory, ItemType::MemoryNote, "n", "n"),
                NOW - 61 * DAY_MS,
            ),
            0,
        )]);
        let fresh = world(vec![active(
            modified(item(Source::Memory, ItemType::MemoryNote, "n", "n"), NOW),
            0,
        )]);

        assert_eq!(
            of_kind(&old, InsightKind::StaleMemory)[0].text,
            "1 memory note hasn’t changed in 60 days."
        );
        assert_eq!(of_kind(&fresh, InsightKind::StaleMemory), Vec::new());
    }

    #[test]
    fn at_most_five_stale_notes_are_linked() {
        let notes = (0..7)
            .map(|i| {
                active(
                    modified(
                        item(Source::Memory, ItemType::MemoryNote, &format!("n{i}"), "n"),
                        NOW - (70 + i) * DAY_MS,
                    ),
                    0,
                )
            })
            .collect();
        let world = world(notes);

        let found = of_kind(&world, InsightKind::StaleMemory);

        assert_eq!(found[0].text, "7 memory notes haven’t changed in 60 days.");
        assert_eq!(found[0].links.len(), MAX_LINKS);
    }

    #[test]
    fn insights_are_ordered_by_tone_and_within_a_tone_by_kind() {
        let release = |source: Source| item(source, ItemType::Skill, "release", "Release");
        let world = with_problems(
            world(vec![
                active(
                    modified(
                        item(Source::Memory, ItemType::MemoryNote, "old", "old"),
                        NOW - 90 * DAY_MS,
                    ),
                    0,
                ),
                shadowed_by(release(Source::User), "project/skill/release"),
                active(described(release(Source::Project), 5), 10),
                active(
                    item(Source::User, ItemType::McpServer, "db", "db"),
                    WARNING_TOKENS + 1,
                ),
            ]),
            vec![problem(None, "Broken", None)],
        );

        let found = run(&world);

        assert_eq!(
            found
                .iter()
                .map(|insight| (insight.kind, insight.tone))
                .collect::<Vec<_>>(),
            [
                (InsightKind::OverWarning, InsightTone::Attention),
                (InsightKind::Problem, InsightTone::Attention),
                (InsightKind::Duplicate, InsightTone::Info),
                (InsightKind::StaleMemory, InsightTone::Info),
                (InsightKind::Descriptions, InsightTone::Fine),
            ]
        );
    }

    fn hook(source: Source, event: &str) -> Item {
        item(source, ItemType::Hook, event, event)
    }

    #[test]
    fn one_active_context_hook_is_named_in_the_singular_with_a_link_to_its_row() {
        let world = world(vec![active(hook(Source::User, "SessionStart"), 0)]);

        let found = of_kind(&world, InsightKind::ContextHooks);

        assert_eq!(
            found,
            vec![Insight {
                key: "context-hooks".into(),
                kind: InsightKind::ContextHooks,
                tone: InsightTone::Info,
                text:
                    "1 hook adds its output to every session. What it prints isn’t in the estimate."
                        .into(),
                links: vec![Link::for_item(&world.0.items[0])],
            }]
        );
    }

    #[test]
    fn several_context_hooks_are_counted_in_the_plural_and_link_to_up_to_five_rows() {
        let events = [
            "SessionStart",
            "UserPromptSubmit",
            "PostToolUse",
            "SubagentStart",
        ];
        let mut specs: Vec<Spec> = events
            .iter()
            .map(|event| active(hook(Source::User, event), 0))
            .collect();
        specs.push(active(hook(Source::Project, "PostToolUse"), 0));
        specs.push(active(hook(Source::ProjectLocal, "SessionStart"), 0));
        let world = world(specs);

        let found = of_kind(&world, InsightKind::ContextHooks);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].text,
            "6 hooks add their output to every session. What they print isn’t in the estimate."
        );
        assert_eq!(
            targets(&found[0]),
            [
                "user/hook/SessionStart",
                "user/hook/UserPromptSubmit",
                "user/hook/PostToolUse",
                "user/hook/SubagentStart",
                "project/hook/PostToolUse",
            ]
        );
    }

    #[test]
    fn only_active_hooks_on_context_events_count() {
        let world = world(vec![
            active(hook(Source::User, "Stop"), 0),
            active(hook(Source::User, "PreToolUse"), 0),
            not_loading(
                hook(Source::Project, "PostToolUse"),
                0,
                ItemState::PluginDisabled,
            ),
            not_loading(
                hook(Source::ProjectLocal, "SessionStart"),
                0,
                ItemState::Shadowed,
            ),
            active(hook(Source::Memory, "UserPromptSubmit"), 0),
        ]);

        let found = of_kind(&world, InsightKind::ContextHooks);

        assert_eq!(found.len(), 1);
        assert!(found[0].text.starts_with("1 hook adds its output"));
        assert_eq!(targets(&found[0]), ["memory/hook/UserPromptSubmit"]);
    }

    #[test]
    fn without_a_context_hook_there_is_no_context_hooks_insight() {
        let world = world(vec![
            active(hook(Source::User, "Stop"), 0),
            not_loading(
                hook(Source::User, "PostToolUse"),
                0,
                ItemState::PluginDisabled,
            ),
        ]);

        assert_eq!(of_kind(&world, InsightKind::ContextHooks), Vec::new());
        assert_eq!(
            serde_json::to_value(InsightKind::ContextHooks).unwrap(),
            "contextHooks"
        );
    }

    #[test]
    fn an_environment_without_anything_to_flag_has_no_insights() {
        assert_eq!(run(&world(Vec::new())), Vec::new());
    }

    #[test]
    fn insights_serialize_with_the_names_the_page_reads() {
        let world = world(vec![active(
            item(Source::User, ItemType::McpServer, "db", "db"),
            WARNING_TOKENS + 1,
        )]);

        let value = serde_json::to_value(&run(&world)[0]).unwrap();

        assert_eq!(
            value,
            json!({
                "key": "over-warning",
                "kind": "overWarning",
                "tone": "attention",
                "text": "Every session loads more than 30k tokens, the threshold set in Settings.",
                "links": [],
            })
        );
        for (kind, expected) in [
            (InsightKind::Problem, "problem"),
            (InsightKind::LargestFile, "largestFile"),
            (InsightKind::Descriptions, "descriptions"),
            (InsightKind::Duplicate, "duplicate"),
            (InsightKind::HeavyImport, "heavyImport"),
            (InsightKind::StaleMemory, "staleMemory"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), expected);
        }
        for (tone, expected) in [(InsightTone::Info, "info"), (InsightTone::Fine, "fine")] {
            assert_eq!(serde_json::to_value(tone).unwrap(), expected);
        }
    }
}
