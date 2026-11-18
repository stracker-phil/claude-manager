//! The summary of the selected sidebar group while no row is shown: what the source, plugin or type is, how many
//! items it has, what they add every session and when used, and the files they are read from.

use std::collections::BTreeSet;
use std::path::Path;

use super::labels::type_note;
use super::scope::{ScopeFact, ScopeSummary, scope_summary};
use super::tally::{GroupTally, group_tally};
use crate::cost;
use crate::environment::Environment;
use crate::environment::profiles::tildify;
use crate::scan::{Scan, Source, TYPES};
use crate::store::ui::SidebarMode;

/// The files a summary lists one by one; more are summed up in the last line.
const MAX_FILES: usize = 12;

/// The summary of the group keyed `group` in `mode`; none for All Items or a key the sidebar doesn't have.
pub fn group_summary(
    environment: &Environment,
    scan: &Scan,
    mode: SidebarMode,
    group: Option<&str>,
    home: &Path,
) -> Option<ScopeSummary> {
    let key = group?;
    if mode == SidebarMode::Types {
        return type_summary(environment, key);
    }
    let source = source_of(scan, key)?;
    let tally = group_tally(environment, SidebarMode::Sources, key);
    let base = scope_summary(scan, group, home)
        .unwrap_or_else(|| source_fallback_summary(&source, tally.as_ref(), environment));
    Some(ScopeSummary {
        facts: tally_facts(tally.as_ref())
            .into_iter()
            .chain(base.facts)
            .collect(),
        files: files_of(scan, &source, home),
        ..base
    })
}

/// A source that is no plugin: its sidebar label (else its own) and what it is.
fn source_fallback_summary(
    source: &Source,
    tally: Option<&GroupTally>,
    environment: &Environment,
) -> ScopeSummary {
    ScopeSummary {
        kind: "Source".into(),
        title: tally.map_or_else(|| source.label(), |tally| tally.label.clone()),
        lead: Some(source_lead(source, environment)),
        facts: Vec::new(),
        files: Vec::new(),
    }
}

fn type_summary(environment: &Environment, key: &str) -> Option<ScopeSummary> {
    let info = TYPES.iter().find(|info| info.id == key)?;
    let tally = group_tally(environment, SidebarMode::Types, key);
    Some(ScopeSummary {
        kind: "Type".into(),
        title: info.plural.into(),
        lead: Some(type_note(info.item_type).into()),
        facts: tally_facts(tally.as_ref()),
        files: Vec::new(),
    })
}

/// Plugins are keyed by their id, so only the scan knows them.
fn source_of(scan: &Scan, key: &str) -> Option<Source> {
    [
        Source::Managed,
        Source::Synced,
        Source::User,
        Source::Project,
        Source::ProjectLocal,
        Source::Memory,
        Source::Connectors,
    ]
    .into_iter()
    .chain(scan.plugins.iter().map(|plugin| Source::Plugin {
        id: plugin.id.clone(),
    }))
    .find(|source| source.key() == key)
}

/// A group of only hooks and settings files costs nothing in context, so it gets no token figures.
fn tally_facts(tally: Option<&GroupTally>) -> Vec<ScopeFact> {
    let items = ScopeFact::text("Items", tally.map_or(0, |t| t.count).to_string());
    match tally {
        Some(t) if t.reaches_context => {
            let when_used = match t.when_used {
                0 => "Nothing more".into(),
                tokens => format!("Up to {} tokens", cost::format_tokens(tokens)),
            };
            vec![
                items,
                ScopeFact::text(
                    "Every session",
                    format!("{} tokens", cost::format_tokens(t.every_session)),
                ),
                ScopeFact::text("When used", when_used),
            ]
        }
        Some(t) if t.count > 0 => vec![
            items,
            ScopeFact::text("Every session", "Nothing in context"),
        ],
        _ => vec![items],
    }
}

fn source_lead(source: &Source, environment: &Environment) -> String {
    let project = environment.project.as_ref();
    match source {
        Source::Managed => {
            "Set by your organization through managed settings on this Mac; read-only".into()
        }
        Source::Synced => "From your Claude account; read-only".into(),
        Source::User => format!(
            "Your user settings in {}, for every project",
            environment.profile.display_path
        ),
        Source::Project => project.map_or_else(
            || "The open project's shared files".into(),
            |project| {
                format!(
                    "Shared with everyone who works on {}, in {}",
                    project.name, project.display_path
                )
            },
        ),
        Source::ProjectLocal => "Only you, in this project; not shared".into(),
        Source::Memory => "Notes Claude keeps for this project and reads when it needs them".into(),
        Source::Connectors => {
            "MCP servers claude mcp list reports, such as your Claude account’s connectors".into()
        }
        Source::Plugin { .. } => "A plugin; read-only".into(),
    }
}

/// The files the source's items are read from, sorted, each once.
fn files_of(scan: &Scan, source: &Source, home: &Path) -> Vec<String> {
    let files: BTreeSet<String> = scan
        .items
        .iter()
        .filter(|item| item.source == *source)
        .flat_map(|item| item.path.iter().chain(item.extra_files.iter()))
        .map(|path| tildify(home, path))
        .collect();
    let more = files.len().saturating_sub(MAX_FILES);
    let mut shown: Vec<String> = files.into_iter().take(MAX_FILES).collect();
    if more > 0 {
        shown.push(format!("and {more} more"));
    }
    shown
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::Cost;
    use crate::environment::{EnvItem, ItemState, ProfileInfo, ProjectInfo};
    use crate::scan::{Item, ItemType, PluginInfo};

    const HOME: &str = "/w/home";

    type Spec = (Item, Cost, ItemState);

    fn item(source: Source, item_type: ItemType, slug: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), slug.into())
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
        )
    }

    fn world(specs: Vec<Spec>, plugins: Vec<PluginInfo>) -> (Environment, Scan) {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        let environment = Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: Some(ProjectInfo::new(&paths, Path::new("/w/home/projects/app"))),
            items: specs
                .iter()
                .map(|(item, cost, state)| EnvItem::new(item, *cost, *state, None))
                .collect(),
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(crate::scan::ItemType, cost::Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &cost::Budget::from(0)),
        };
        let scan = Scan {
            items: specs.into_iter().map(|spec| spec.0).collect(),
            plugins,
            ..Scan::default()
        };
        (environment, scan)
    }

    fn summarize(
        world: &(Environment, Scan),
        mode: SidebarMode,
        group: Option<&str>,
    ) -> Option<ScopeSummary> {
        group_summary(&world.0, &world.1, mode, group, Path::new(HOME))
    }

    fn plugin_source() -> Source {
        Source::Plugin {
            id: "review-kit@example-tools".into(),
        }
    }

    fn plugin_info() -> PluginInfo {
        PluginInfo {
            id: "review-kit@example-tools".into(),
            name: "review-kit".into(),
            root: PathBuf::from("/w/home/.claude/plugins/review-kit"),
            enabled: true,
            version: None,
            description: Some("Checks pull requests.".into()),
            marketplace: String::new(),
            marketplace_source: None,
            scope: None,
            switches: Vec::new(),
        }
    }

    fn facts(summary: &ScopeSummary) -> Vec<(&str, &str)> {
        summary
            .facts
            .iter()
            .map(|fact| (fact.label.as_str(), fact.value.as_str()))
            .collect()
    }

    fn user_world() -> (Environment, Scan) {
        world(
            vec![
                spec(
                    at(
                        item(Source::User, ItemType::Rule, "style"),
                        "/w/home/.claude/rules/style.md",
                    ),
                    100,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at(
                        item(Source::User, ItemType::Skill, "release-notes"),
                        "/w/home/.claude/skills/release-notes/SKILL.md",
                    ),
                    50,
                    400,
                    ItemState::Active,
                ),
                spec(
                    item(Source::User, ItemType::Rule, "retired"),
                    7_000,
                    3_000,
                    ItemState::Shadowed,
                ),
            ],
            Vec::new(),
        )
    }

    #[test]
    fn a_source_summary_names_the_source_says_what_it_is_and_counts_what_it_adds() {
        let summary = summarize(&user_world(), SidebarMode::Sources, Some("user")).unwrap();

        assert_eq!(summary.kind, "Source");
        assert_eq!(summary.title, "User (Default)");
        assert_eq!(
            summary.lead.as_deref(),
            Some("Your user settings in ~/.claude, for every project")
        );
        assert_eq!(
            facts(&summary),
            [
                ("Items", "3"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(150)).as_str()
                ),
                (
                    "When used",
                    format!("Up to {} tokens", cost::format_tokens(400)).as_str()
                ),
            ]
        );
    }

    #[test]
    fn a_source_leads_by_what_it_is() {
        let item_of =
            |source: Source| spec(item(source, ItemType::Rule, "r"), 1, 0, ItemState::Active);
        let world = world(
            vec![
                item_of(Source::Managed),
                item_of(Source::Synced),
                item_of(Source::Project),
                item_of(Source::ProjectLocal),
                item_of(Source::Memory),
                item_of(Source::Connectors),
            ],
            Vec::new(),
        );

        for (key, kind, lead) in [
            (
                "managed",
                "Source",
                "Set by your organization through managed settings on this Mac; read-only",
            ),
            ("synced", "Source", "From your Claude account; read-only"),
            (
                "project",
                "Source",
                "Shared with everyone who works on app, in ~/projects/app",
            ),
            (
                "project-local",
                "Source",
                "Only you, in this project; not shared",
            ),
            (
                "memory",
                "Source",
                "Notes Claude keeps for this project and reads when it needs them",
            ),
            (
                "connectors",
                "Source",
                "MCP servers claude mcp list reports, such as your Claude account’s connectors",
            ),
        ] {
            let summary = summarize(&world, SidebarMode::Sources, Some(key)).unwrap();

            assert_eq!(summary.kind, kind, "{key}");
            assert_eq!(summary.lead.as_deref(), Some(lead), "{key}");
        }
    }

    #[test]
    fn a_source_whose_items_add_nothing_when_used_says_nothing_more() {
        let world = world(
            vec![spec(
                item(Source::User, ItemType::Rule, "style"),
                100,
                0,
                ItemState::Active,
            )],
            Vec::new(),
        );

        let summary = summarize(&world, SidebarMode::Sources, Some("user")).unwrap();

        assert_eq!(
            facts(&summary),
            [
                ("Items", "1"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(100)).as_str()
                ),
                ("When used", "Nothing more"),
            ]
        );
    }

    #[test]
    fn a_source_of_only_hooks_and_settings_says_nothing_in_context() {
        let world = world(
            vec![
                spec(
                    item(Source::User, ItemType::Hook, "Stop"),
                    0,
                    0,
                    ItemState::Active,
                ),
                spec(
                    item(Source::User, ItemType::Settings, "settings.json"),
                    0,
                    0,
                    ItemState::Active,
                ),
            ],
            Vec::new(),
        );

        let summary = summarize(&world, SidebarMode::Sources, Some("user")).unwrap();

        assert_eq!(
            facts(&summary),
            [("Items", "2"), ("Every session", "Nothing in context")]
        );
    }

    #[test]
    fn a_source_without_items_only_counts_zero_items() {
        let world = world(Vec::new(), Vec::new());

        let summary = summarize(&world, SidebarMode::Sources, Some("user")).unwrap();

        assert_eq!(facts(&summary), [("Items", "0")]);
        assert_eq!(summary.files, Vec::<String>::new());
    }

    #[test]
    fn a_plugin_summary_puts_the_counts_before_the_plugins_own_facts() {
        let world = world(
            vec![spec(
                at(
                    item(plugin_source(), ItemType::Agent, "review-kit:auditor"),
                    "/w/home/.claude/plugins/review-kit/agents/auditor.md",
                ),
                25,
                600,
                ItemState::Active,
            )],
            vec![plugin_info()],
        );

        let summary = summarize(
            &world,
            SidebarMode::Sources,
            Some("plugin:review-kit@example-tools"),
        )
        .unwrap();

        assert_eq!(summary.kind, "Plugin");
        assert_eq!(summary.title, "review-kit");
        assert_eq!(summary.lead.as_deref(), Some("Checks pull requests."));
        assert_eq!(
            facts(&summary),
            [
                ("Items", "1"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(25)).as_str()
                ),
                (
                    "When used",
                    format!("Up to {} tokens", cost::format_tokens(600)).as_str()
                ),
                ("Status", "On"),
                ("Settings", "No settings file names it, so it is on"),
                ("Folder", "~/.claude/plugins/review-kit"),
            ]
        );
        assert_eq!(
            summary.files,
            ["~/.claude/plugins/review-kit/agents/auditor.md"]
        );
    }

    #[test]
    fn a_plugin_that_is_off_counts_its_items_but_adds_no_tokens() {
        let world = world(
            vec![spec(
                item(plugin_source(), ItemType::Agent, "review-kit:auditor"),
                25,
                600,
                ItemState::PluginDisabled,
            )],
            vec![PluginInfo {
                enabled: false,
                ..plugin_info()
            }],
        );

        let summary = summarize(
            &world,
            SidebarMode::Sources,
            Some("plugin:review-kit@example-tools"),
        )
        .unwrap();

        assert_eq!(
            facts(&summary)[..3],
            [
                ("Items", "1"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(0)).as_str()
                ),
                ("When used", "Nothing more"),
            ]
        );
    }

    #[test]
    fn a_type_summary_says_how_the_type_loads_and_what_its_items_add() {
        let world = user_world();

        let summary = summarize(&world, SidebarMode::Types, Some("skill")).unwrap();

        assert_eq!(summary.kind, "Type");
        assert_eq!(summary.title, "Skills");
        assert_eq!(
            summary.lead.as_deref(),
            Some("Descriptions load every session, the rest when used")
        );
        assert_eq!(
            facts(&summary),
            [
                ("Items", "1"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(50)).as_str()
                ),
                (
                    "When used",
                    format!("Up to {} tokens", cost::format_tokens(400)).as_str()
                ),
            ]
        );
        assert_eq!(summary.files, Vec::<String>::new());
    }

    #[test]
    fn a_type_summary_counts_every_item_but_only_active_ones_add_tokens() {
        let summary = summarize(&user_world(), SidebarMode::Types, Some("rule")).unwrap();

        assert_eq!(
            facts(&summary),
            [
                ("Items", "2"),
                (
                    "Every session",
                    format!("{} tokens", cost::format_tokens(100)).as_str()
                ),
                ("When used", "Nothing more"),
            ]
        );
    }

    #[test]
    fn a_summary_lists_the_files_its_items_are_read_from_sorted_and_with_a_tilde() {
        let skill = Item {
            extra_files: vec![
                PathBuf::from("/w/home/.claude/skills/release-notes/template.md"),
                PathBuf::from("/w/home/.claude/skills/release-notes/SKILL.md"),
            ],
            ..at(
                item(Source::User, ItemType::Skill, "release-notes"),
                "/w/home/.claude/skills/release-notes/SKILL.md",
            )
        };
        let world = world(
            vec![
                spec(skill, 1, 0, ItemState::Active),
                spec(
                    at(
                        item(Source::User, ItemType::Rule, "style"),
                        "/w/home/.claude/rules/style.md",
                    ),
                    1,
                    0,
                    ItemState::Active,
                ),
                spec(
                    at(
                        item(Source::User, ItemType::Rule, "shared"),
                        "/w/shared/rules.md",
                    ),
                    1,
                    0,
                    ItemState::Active,
                ),
            ],
            Vec::new(),
        );

        let summary = summarize(&world, SidebarMode::Sources, Some("user")).unwrap();

        assert_eq!(
            summary.files,
            [
                "/w/shared/rules.md",
                "~/.claude/rules/style.md",
                "~/.claude/skills/release-notes/SKILL.md",
                "~/.claude/skills/release-notes/template.md",
            ]
        );
    }

    #[test]
    fn a_summary_caps_its_files_at_twelve_and_counts_the_rest() {
        let specs = (1..=14)
            .map(|n| {
                spec(
                    at(
                        item(Source::User, ItemType::Rule, &format!("r{n:02}")),
                        &format!("/w/home/.claude/rules/r{n:02}.md"),
                    ),
                    1,
                    0,
                    ItemState::Active,
                )
            })
            .collect();
        let world = world(specs, Vec::new());

        let files = summarize(&world, SidebarMode::Sources, Some("user"))
            .unwrap()
            .files;

        assert_eq!(files.len(), 13);
        assert_eq!(files[0], "~/.claude/rules/r01.md");
        assert_eq!(files[11], "~/.claude/rules/r12.md");
        assert_eq!(files[12], "and 2 more");
    }

    #[test]
    fn exactly_twelve_files_are_all_listed() {
        let specs = (1..=12)
            .map(|n| {
                spec(
                    at(
                        item(Source::User, ItemType::Rule, &format!("r{n:02}")),
                        &format!("/w/home/.claude/rules/r{n:02}.md"),
                    ),
                    1,
                    0,
                    ItemState::Active,
                )
            })
            .collect();
        let world = world(specs, Vec::new());

        let files = summarize(&world, SidebarMode::Sources, Some("user"))
            .unwrap()
            .files;

        assert_eq!(files.len(), 12);
        assert_eq!(files[11], "~/.claude/rules/r12.md");
    }

    #[test]
    fn no_group_or_an_unknown_key_has_no_summary() {
        let world = user_world();

        for (mode, group) in [
            (SidebarMode::Sources, None),
            (SidebarMode::Types, None),
            (SidebarMode::Sources, Some("all")),
            (SidebarMode::Sources, Some("plugin:gone@example-tools")),
            (SidebarMode::Sources, Some("skill")),
            (SidebarMode::Types, Some("user")),
            (SidebarMode::Types, Some("nope")),
        ] {
            assert_eq!(summarize(&world, mode, group), None, "{mode:?} {group:?}");
        }
    }

    #[test]
    fn a_source_summary_serializes_its_kind_and_files_and_a_type_summary_leaves_files_out() {
        let world = user_world();

        let source = summarize(&world, SidebarMode::Sources, Some("user")).unwrap();
        let by_type = summarize(&world, SidebarMode::Types, Some("rule")).unwrap();

        let source = serde_json::to_value(&source).unwrap();
        assert_eq!(source["kind"], "Source");
        assert_eq!(
            source["files"],
            json!([
                "~/.claude/rules/style.md",
                "~/.claude/skills/release-notes/SKILL.md"
            ])
        );
        let by_type = serde_json::to_value(&by_type).unwrap();
        assert_eq!(by_type["kind"], "Type");
        assert!(by_type.get("files").is_none());
    }
}
