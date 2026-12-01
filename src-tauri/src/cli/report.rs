//! What the running app answers the reading subcommands with: compact reports built from the list, the detail, the
//! session preview and the overview. They are the `--json` output and what `text` prints for people.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::cost::WindowShare;
use crate::detail::ItemDetail;
use crate::detail::properties::{Property, PropertyValue};
use crate::environment::Environment;
use crate::list::{ListQuery, ListRow, ListView, RowKind};
use crate::overview::{InsightTone, Link, Overview};
use crate::preview::SessionPreview;
use crate::store::ui::SidebarMode;

/// The reply to `sources`, `types` and `files`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ListReport {
    pub mode: SidebarMode,
    /// The sidebar group the filter named.
    pub group: Option<String>,
    /// The filter's words when it named no group.
    pub search: Option<String>,
    pub sections: Vec<SectionReport>,
    /// Why nothing is listed.
    pub empty: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SectionReport {
    pub title: Option<String>,
    pub note: Option<String>,
    pub rows: Vec<RowReport>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RowReport {
    pub id: String,
    pub kind: RowKind,
    pub name: String,
    pub detail: String,
    pub depth: u32,
    /// The every-session cost (a folder: its file count); empty for none.
    pub figure: String,
    pub path: Option<PathBuf>,
    /// Shadowed, waiting for approval, not the chosen style, a broken import.
    pub dimmed: bool,
}

impl ListReport {
    pub fn new(query: &ListQuery, view: &ListView) -> Self {
        Self {
            mode: query.mode,
            group: query.group.clone(),
            search: (!query.search.is_empty()).then(|| query.search.clone()),
            sections: view
                .sections
                .iter()
                .map(|section| SectionReport {
                    title: section.title.clone(),
                    note: section.note.clone(),
                    rows: section.rows.iter().map(RowReport::new).collect(),
                })
                .collect(),
            empty: view.empty.as_ref().map(|empty| empty.text.clone()),
        }
    }
}

impl RowReport {
    fn new(row: &ListRow) -> Self {
        Self {
            id: row.id.clone(),
            kind: row.kind,
            name: row.name.clone(),
            detail: cli_detail(row),
            depth: row.depth,
            figure: row.figure.clone(),
            path: row.path.clone(),
            dimmed: row.dimmed,
        }
    }
}

/// Why the row is grayed, else its muted text, else its second line.
fn cli_detail(row: &ListRow) -> String {
    let texts = [
        row.reason.as_deref().unwrap_or(""),
        &row.detail,
        &row.description,
    ];
    texts
        .into_iter()
        .find(|text| !text.is_empty())
        .unwrap_or("")
        .to_string()
}

/// The reply to `item` and `file`: the row's detail without its body.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ItemReport {
    /// The row id the window selected.
    pub id: String,
    pub title: String,
    /// The type's label (`Skill`), or `File`.
    pub kind: String,
    pub source: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub notice: Option<String>,
    /// Why it doesn't load, or that nothing loads the file.
    pub state: Option<String>,
    pub path: Option<PathBuf>,
    /// The path with `~` for the home folder.
    pub display_path: Option<String>,
    /// `≈ 120`; `None` when nothing loads every session.
    pub every_session: Option<String>,
    pub when_used: Option<String>,
    pub read_only: bool,
    /// Why it can't be edited; `None` when it can.
    pub edit_blocked: Option<String>,
    pub properties: Vec<PropertyReport>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PropertyReport {
    /// The heading it stands under (an MCP server's `Server`), if any.
    pub group: Option<String>,
    pub label: String,
    /// The value as one line; secrets stay masked.
    pub value: String,
}

impl ItemReport {
    pub fn new(detail: &ItemDetail) -> Self {
        let own = detail
            .properties
            .iter()
            .map(|property| PropertyReport::new(None, property));
        let grouped = detail.groups.iter().flat_map(|group| {
            group
                .rows
                .iter()
                .map(|property| PropertyReport::new(Some(&group.title), property))
        });
        Self {
            id: detail.id.clone(),
            title: detail.title.clone(),
            kind: detail.kind_label.clone(),
            source: detail.source_label.clone(),
            slug: detail.slug.clone(),
            description: detail.lead.clone(),
            notice: detail.notice.clone(),
            state: detail.state_note.clone(),
            path: detail.path.clone(),
            display_path: detail.display_path.clone(),
            every_session: detail
                .cost
                .as_ref()
                .and_then(|cost| cost.every_session.clone()),
            when_used: detail.cost.as_ref().and_then(|cost| cost.when_used.clone()),
            read_only: detail.read_only,
            edit_blocked: detail.edit_blocked.clone(),
            properties: own.chain(grouped).collect(),
        }
    }
}

/// Joins a list's items and a table's pairs on one line.
const LIST_SEPARATOR: &str = ", ";

impl PropertyReport {
    fn new(group: Option<&str>, property: &Property) -> Self {
        let value = match &property.value {
            PropertyValue::Text { text } | PropertyValue::Code { text } => text.clone(),
            PropertyValue::List { items, .. } => items.join(LIST_SEPARATOR),
            PropertyValue::Pairs { pairs } => pairs
                .iter()
                .map(|pair| format!("{}={}", pair.key, pair.value))
                .collect::<Vec<_>>()
                .join(LIST_SEPARATOR),
            PropertyValue::Flag { on } => if *on { "On" } else { "Off" }.to_string(),
            PropertyValue::Swatch { name, .. } => name.clone(),
        };
        Self {
            group: group.map(str::to_string),
            label: property.label.clone(),
            value,
        }
    }
}

/// A context window and the share a session's start takes of it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowReport {
    /// `200k`, `1M`.
    pub label: String,
    /// `9%`, `<1%`.
    pub percent: String,
}

fn windows(shares: &[WindowShare]) -> Vec<WindowReport> {
    shares
        .iter()
        .map(|share| WindowReport {
            label: share.label.clone(),
            percent: share.percent.clone(),
        })
        .collect()
}

/// The reply to `session`: what a new session starts with, in order.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionReport {
    pub tokens: u32,
    /// `≈ 12k`.
    pub total: String,
    pub windows: Vec<WindowReport>,
    /// The total is above the warning threshold.
    pub warning: bool,
    pub blocks: Vec<BlockReport>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlockReport {
    /// `core`, an item id, `skills`, `agents`, `mcp`.
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub tokens: u32,
    /// `≈ 1.2k`.
    pub amount: String,
    /// A file's imports, or a listing's items.
    pub lines: Vec<LineReport>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LineReport {
    pub label: String,
    pub detail: String,
    pub amount: String,
    pub depth: u32,
}

impl SessionReport {
    pub fn new(preview: &SessionPreview) -> Self {
        Self {
            tokens: preview.tokens,
            total: preview.total.clone(),
            windows: windows(&preview.windows),
            warning: preview.warning,
            blocks: preview
                .blocks
                .iter()
                .map(|block| BlockReport {
                    key: block.key.clone(),
                    title: block.title.clone(),
                    subtitle: block.subtitle.clone(),
                    tokens: block.tokens,
                    amount: block.amount.clone(),
                    lines: block
                        .lines
                        .iter()
                        .map(|line| LineReport::new(&line.link, &line.amount, line.depth))
                        .collect(),
                })
                .collect(),
        }
    }
}

impl LineReport {
    fn new(link: &Link, amount: &str, depth: u32) -> Self {
        Self {
            label: link.label.clone(),
            detail: link.detail.clone(),
            amount: amount.to_string(),
            depth,
        }
    }
}

/// The reply to `environment`: the open environment's totals, what is worth a look and where the tokens go.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentReport {
    /// `Default`, `Work`.
    pub profile: String,
    pub profile_path: PathBuf,
    /// The project folder's name; `None` without a project.
    pub project: Option<String>,
    pub project_path: Option<PathBuf>,
    /// `≈ 18k`, the core share included.
    pub every_session: String,
    pub when_used: String,
    pub windows: Vec<WindowReport>,
    pub model: String,
    pub warning: bool,
    pub insights: Vec<InsightReport>,
    pub breakdown: Vec<CategoryReport>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InsightReport {
    pub tone: InsightTone,
    pub text: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryReport {
    pub label: String,
    pub tokens: u32,
    pub amount: String,
    pub percent: String,
    pub items: Vec<LineReport>,
}

impl EnvironmentReport {
    pub fn new(environment: &Environment, overview: &Overview) -> Self {
        Self {
            profile: environment.profile.name.clone(),
            profile_path: environment.profile.path.clone(),
            project: environment.project.as_ref().map(|p| p.name.clone()),
            project_path: environment.project.as_ref().map(|p| p.path.clone()),
            every_session: overview.every_session.clone(),
            when_used: overview.when_used.clone(),
            windows: windows(&overview.windows),
            model: overview.model.clone(),
            warning: overview.warning,
            insights: overview
                .insights
                .iter()
                .map(|insight| InsightReport {
                    tone: insight.tone,
                    text: insight.text.clone(),
                })
                .collect(),
            breakdown: overview
                .breakdown
                .iter()
                .map(|category| CategoryReport {
                    label: category.label.clone(),
                    tokens: category.tokens,
                    amount: category.amount.clone(),
                    percent: category.percent.clone(),
                    items: category
                        .items
                        .iter()
                        .map(|item| LineReport::new(&item.link, &item.amount, 0))
                        .collect(),
                })
                .collect(),
        }
    }
}

/// The reply to `open`: the environment now open.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenReport {
    pub profile: PathBuf,
    pub project: Option<PathBuf>,
}

/// The reply to `launch`: how the launch went.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchReport {
    pub message: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::cost::{self, Category, Cost};
    use crate::detail::DetailCost;
    use crate::detail::properties::{MASK, Pair, PropertyGroup};
    use crate::environment::{ProfileInfo, ProjectInfo};
    use crate::list::{EmptyList, Icon, ListSection, Places, SidebarGroup};
    use crate::overview::{BreakdownCategory, BreakdownItem, ContextPanel, Insight, InsightKind};
    use crate::preview::{PreviewBlock, PreviewLine};
    use crate::scan::ItemType;

    fn list_row(id: &str, name: &str, figure: &str) -> ListRow {
        ListRow {
            id: id.into(),
            path: Some(PathBuf::from("/w/home/.claude/CLAUDE.md")),
            kind: RowKind::Item,
            icon: Icon::ClaudeMd,
            name: name.into(),
            detail: "user".into(),
            description: String::new(),
            warning: false,
            load: None,
            new_file: false,
            removable: false,
            plugin: None,
            winner: None,
            depth: 1,
            figure: figure.into(),
            when_used: Some("+1k when used".into()),
            dimmed: true,
            reason: None,
            tooltip: Some("tip".into()),
            places: Places::default(),
            operations: Vec::new(),
            category: None,
        }
    }

    fn view(sections: Vec<ListSection>, empty: Option<EmptyList>) -> ListView {
        ListView {
            title: "All Items".into(),
            subtitle: String::new(),
            all: SidebarGroup {
                key: "all".into(),
                label: "All Items".into(),
                icon: Icon::All,
                count: 0,
                count_label: "0".into(),
                tooltip: None,
                dimmed: false,
                plugin: None,
                tokens: 0,
            },
            sidebar: Vec::new(),
            sections,
            empty,
            scope: None,
        }
    }

    fn query(mode: SidebarMode, group: Option<&str>, search: &str) -> ListQuery {
        ListQuery {
            mode,
            group: group.map(String::from),
            search: search.into(),
            ..ListQuery::default()
        }
    }

    #[test]
    fn a_list_report_carries_the_mode_group_search_and_sections() {
        let section = ListSection {
            key: "user".into(),
            title: Some("User".into()),
            note: Some("~/.claude".into()),
            count: 1,
            rows: vec![list_row("user/claude-md/CLAUDE.md", "CLAUDE.md", "200")],
        };

        let report = ListReport::new(
            &query(SidebarMode::Sources, Some("user"), ""),
            &view(vec![section], None),
        );

        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            json!({
                "mode": "sources",
                "group": "user",
                "search": null,
                "sections": [{
                    "title": "User",
                    "note": "~/.claude",
                    "rows": [{
                        "id": "user/claude-md/CLAUDE.md",
                        "kind": "item",
                        "name": "CLAUDE.md",
                        "detail": "user",
                        "depth": 1,
                        "figure": "200",
                        "path": "/w/home/.claude/CLAUDE.md",
                        "dimmed": true,
                    }],
                }],
                "empty": null,
            })
        );
    }

    #[test]
    fn a_row_reports_why_it_is_grayed_else_its_muted_text_else_its_second_line() {
        for (reason, detail, description, expected) in [
            (
                Some("Shadowed"),
                "release-notes",
                "Drafts notes",
                "Shadowed",
            ),
            (None, "release-notes", "Drafts notes", "release-notes"),
            (None, "", "Drafts notes", "Drafts notes"),
            (Some(""), "release-notes", "", "release-notes"),
            (None, "", "", ""),
        ] {
            let row = ListRow {
                reason: reason.map(String::from),
                detail: detail.into(),
                description: description.into(),
                ..list_row("user/skill/release-notes", "Release notes", "30")
            };

            assert_eq!(
                RowReport::new(&row).detail,
                expected,
                "{reason:?} {detail:?} {description:?}"
            );
        }
    }

    #[test]
    fn a_list_report_keeps_the_search_words_only_when_there_are_some() {
        let empty = view(Vec::new(), None);

        let searched = ListReport::new(&query(SidebarMode::Files, None, "review"), &empty);
        let plain = ListReport::new(&query(SidebarMode::Files, None, ""), &empty);

        assert_eq!(searched.search.as_deref(), Some("review"));
        assert_eq!(searched.group, None);
        assert_eq!(plain.search, None);
    }

    #[test]
    fn an_empty_list_report_says_why() {
        let empty = EmptyList {
            text: "No items match “zzz”.".into(),
            clear_search: true,
            clear_every_session: false,
        };

        let report = ListReport::new(
            &query(SidebarMode::Types, None, "zzz"),
            &view(Vec::new(), Some(empty)),
        );

        assert_eq!(report.empty.as_deref(), Some("No items match “zzz”."));
        assert!(report.sections.is_empty());
    }

    fn detail() -> ItemDetail {
        ItemDetail {
            id: "user/skill/release-notes".into(),
            icon: Icon::Skill,
            title: "Release notes".into(),
            kind_label: "Skill".into(),
            source_label: Some("User".into()),
            slug: Some("release-notes".into()),
            lead: Some("Drafts release notes".into()),
            notice: Some("A notice".into()),
            state_note: Some("Shadowed by Release notes (Project)".into()),
            winner: None,
            facts: None,
            issues: Vec::new(),
            load_reason: None,
            properties: Vec::new(),
            cost: Some(DetailCost {
                every_session: Some("≈ 30".into()),
                when_used: Some("+900".into()),
                counted: false,
            }),
            path: Some(PathBuf::from(
                "/w/home/.claude/skills/release-notes/SKILL.md",
            )),
            display_path: Some("~/.claude/skills/release-notes/SKILL.md".into()),
            short_path: None,
            read_only: true,
            body: Vec::new(),
            body_caption: None,
            outline: Vec::new(),
            files: Vec::new(),
            new_file_row: None,
            groups: Vec::new(),
            imports: Vec::new(),
            source: None,
            edit_blocked: Some("Read-only".into()),
        }
    }

    #[test]
    fn an_item_report_maps_the_details_fields_without_its_body() {
        let report = ItemReport::new(&detail());

        assert_eq!(
            report,
            ItemReport {
                id: "user/skill/release-notes".into(),
                title: "Release notes".into(),
                kind: "Skill".into(),
                source: Some("User".into()),
                slug: Some("release-notes".into()),
                description: Some("Drafts release notes".into()),
                notice: Some("A notice".into()),
                state: Some("Shadowed by Release notes (Project)".into()),
                path: Some(PathBuf::from(
                    "/w/home/.claude/skills/release-notes/SKILL.md"
                )),
                display_path: Some("~/.claude/skills/release-notes/SKILL.md".into()),
                every_session: Some("≈ 30".into()),
                when_used: Some("+900".into()),
                read_only: true,
                edit_blocked: Some("Read-only".into()),
                properties: Vec::new(),
            }
        );
    }

    #[test]
    fn an_item_without_a_cost_reports_none() {
        let report = ItemReport::new(&ItemDetail {
            cost: None,
            ..detail()
        });

        assert_eq!((report.every_session, report.when_used), (None, None));
    }

    #[test]
    fn properties_flatten_to_one_line_each_with_grouped_ones_after_the_own() {
        let report = ItemReport::new(&ItemDetail {
            properties: vec![
                Property::new("model", "Model", PropertyValue::text("opus")),
                Property::new("command", "Command", PropertyValue::code("node")),
                Property::new(
                    "tools",
                    "Tools",
                    PropertyValue::code_list(vec!["Read".into(), "Grep".into()]),
                ),
                Property::new(
                    "env",
                    "Environment",
                    PropertyValue::Pairs {
                        pairs: vec![
                            Pair {
                                key: "REGION".into(),
                                value: "eu".into(),
                                masked: false,
                            },
                            Pair {
                                key: "API_TOKEN".into(),
                                value: MASK.into(),
                                masked: true,
                            },
                        ],
                    },
                ),
            ],
            groups: vec![PropertyGroup {
                title: "Server".into(),
                rows: vec![Property::new(
                    "url",
                    "URL",
                    PropertyValue::code("https://example.com/mcp"),
                )],
            }],
            ..detail()
        });

        let lines: Vec<(Option<&str>, &str, &str)> = report
            .properties
            .iter()
            .map(|p| (p.group.as_deref(), p.label.as_str(), p.value.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (None, "Model", "opus"),
                (None, "Command", "node"),
                (None, "Tools", "Read, Grep"),
                (None, "Environment", "REGION=eu, API_TOKEN=••••••"),
                (Some("Server"), "URL", "https://example.com/mcp"),
            ]
        );
    }

    fn windows() -> Vec<WindowShare> {
        vec![
            WindowShare {
                window: 200_000,
                label: "200k".into(),
                share: 0.06,
                percent: "6%".into(),
            },
            WindowShare {
                window: 1_000_000,
                label: "1M".into(),
                share: 0.012,
                percent: "1%".into(),
            },
        ]
    }

    fn window_reports() -> Vec<WindowReport> {
        vec![
            WindowReport {
                label: "200k".into(),
                percent: "6%".into(),
            },
            WindowReport {
                label: "1M".into(),
                percent: "1%".into(),
            },
        ]
    }

    fn link(label: &str, detail: &str) -> Link {
        Link {
            label: label.into(),
            detail: detail.into(),
            places: Places::default(),
        }
    }

    #[test]
    fn a_session_report_maps_the_total_windows_blocks_and_lines() {
        let preview = SessionPreview {
            blocks: vec![PreviewBlock {
                key: "user/claude-md/CLAUDE.md".into(),
                title: "CLAUDE.md".into(),
                subtitle: "User".into(),
                category: Category::ContextFiles,
                tokens: 1_200,
                amount: "≈ 1.2k".into(),
                link: Some(link("CLAUDE.md", "User")),
                lines: vec![PreviewLine {
                    link: link("docs/a.md", "CLAUDE.md"),
                    amount: "420".into(),
                    depth: 2,
                }],
                content: Vec::new(),
                note: None,
            }],
            layers: Vec::new(),
            lead: "What a new session starts with.".into(),
            tokens: 12_000,
            total: "≈ 12k".into(),
            actual_tokens: 12_000,
            change: None,
            delta: None,
            windows: windows(),
            context: "6% of context".into(),
            warning: true,
        };

        assert_eq!(
            SessionReport::new(&preview),
            SessionReport {
                tokens: 12_000,
                total: "≈ 12k".into(),
                windows: window_reports(),
                warning: true,
                blocks: vec![BlockReport {
                    key: "user/claude-md/CLAUDE.md".into(),
                    title: "CLAUDE.md".into(),
                    subtitle: "User".into(),
                    tokens: 1_200,
                    amount: "≈ 1.2k".into(),
                    lines: vec![LineReport {
                        label: "docs/a.md".into(),
                        detail: "CLAUDE.md".into(),
                        amount: "420".into(),
                        depth: 2,
                    }],
                }],
            }
        );
    }

    fn environment(project: bool) -> Environment {
        let paths = crate::claude_paths::ClaudePaths::in_world(std::path::Path::new("/w"));
        Environment {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: project
                .then(|| ProjectInfo::new(&paths, std::path::Path::new("/w/home/projects/shop"))),
            items: Vec::new(),
            problems: Vec::new(),
            totals: cost::totals(std::iter::empty::<(ItemType, Cost)>(), 0),
            model: None,
            output_style: None,
            connectors_pending: false,
            measure: crate::environment::Measure::new(None, None, &cost::Budget::from(0)),
        }
    }

    fn insight(tone: InsightTone, text: &str) -> Insight {
        Insight {
            key: text.into(),
            kind: InsightKind::Problem,
            tone,
            text: text.into(),
            links: Vec::new(),
        }
    }

    fn overview() -> Overview {
        Overview {
            lead: String::new(),
            every_session: "≈ 18k".into(),
            when_used: "+3k".into(),
            items: "0".into(),
            by_source: Vec::new(),
            by_type: Vec::new(),
            footnote: String::new(),
            windows: windows(),
            model: "opus".into(),
            warning: false,
            insights: vec![
                insight(InsightTone::Attention, "A file couldn't be read"),
                insight(InsightTone::Info, "Two skills share a name"),
                insight(InsightTone::Fine, "Descriptions are short"),
            ],
            breakdown: vec![BreakdownCategory {
                category: Category::Skills,
                label: "Skills".into(),
                tokens: 900,
                amount: "900".into(),
                percent: "5%".into(),
                items: vec![BreakdownItem {
                    link: link("Release notes", "User"),
                    amount: "300".into(),
                }],
                note: None,
            }],
            donut: Vec::new(),
            panel: ContextPanel {
                percent: "9%".into(),
                caption: "before you type".into(),
                bars: Vec::new(),
                window_note: "The model setting asks for the 1M window.".into(),
                model_line: "Model setting: opus".into(),
            },
        }
    }

    #[test]
    fn an_environment_report_maps_profile_project_totals_insights_and_breakdown() {
        let environment = environment(true);

        let report = EnvironmentReport::new(&environment, &overview());

        assert_eq!(
            report,
            EnvironmentReport {
                profile: "Default".into(),
                profile_path: environment.profile.path.clone(),
                project: Some("shop".into()),
                project_path: Some(PathBuf::from("/w/home/projects/shop")),
                every_session: "≈ 18k".into(),
                when_used: "+3k".into(),
                windows: window_reports(),
                model: "opus".into(),
                warning: false,
                insights: vec![
                    InsightReport {
                        tone: InsightTone::Attention,
                        text: "A file couldn't be read".into()
                    },
                    InsightReport {
                        tone: InsightTone::Info,
                        text: "Two skills share a name".into()
                    },
                    InsightReport {
                        tone: InsightTone::Fine,
                        text: "Descriptions are short".into()
                    },
                ],
                breakdown: vec![CategoryReport {
                    label: "Skills".into(),
                    tokens: 900,
                    amount: "900".into(),
                    percent: "5%".into(),
                    items: vec![LineReport {
                        label: "Release notes".into(),
                        detail: "User".into(),
                        amount: "300".into(),
                        depth: 0,
                    }],
                }],
            }
        );
    }

    #[test]
    fn an_environment_report_without_a_project_has_none() {
        let report = EnvironmentReport::new(&environment(false), &overview());

        assert_eq!((report.project, report.project_path), (None, None));
    }

    #[test]
    fn reports_serialize_with_camel_case_names() {
        let json =
            serde_json::to_value(EnvironmentReport::new(&environment(false), &overview())).unwrap();

        for key in [
            "profilePath",
            "projectPath",
            "everySession",
            "whenUsed",
            "breakdown",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(
            json["insights"][0],
            json!({ "tone": "attention", "text": "A file couldn't be read" })
        );
    }
}
