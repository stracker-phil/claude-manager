//! The reading subcommands' reports as text for people: aligned columns, nesting by indent, costs on the right.

use super::report::{
    EnvironmentReport, ItemReport, LineReport, ListReport, SessionReport, WindowReport,
};
use crate::overview::InsightTone;

const INDENT: &str = "  ";

fn width(text: &str) -> usize {
    text.chars().count()
}

/// `text` padded with spaces to `columns` characters.
fn pad(text: &str, columns: usize) -> String {
    format!("{text}{}", " ".repeat(columns.saturating_sub(width(text))))
}

/// One line of aligned columns: a label (already indented), a muted detail and a figure.
struct Row {
    label: String,
    detail: String,
    figure: String,
}

/// The labels padded, the figures right-aligned after them, then the details, whose length varies most (paths).
fn columns(rows: &[Row]) -> Vec<String> {
    let label = rows.iter().map(|row| width(&row.label)).max().unwrap_or(0);
    let figure = rows.iter().map(|row| width(&row.figure)).max().unwrap_or(0);
    rows.iter()
        .map(|row| {
            let line = format!(
                "{}  {}{}  {}",
                pad(&row.label, label),
                " ".repeat(figure - width(&row.figure)),
                row.figure,
                row.detail
            );
            line.trim_end().to_string()
        })
        .collect()
}

fn indent(depth: u32) -> String {
    INDENT.repeat(depth as usize + 1)
}

fn window_text(windows: &[WindowReport]) -> String {
    windows
        .iter()
        .map(|window| format!("{} of {}", window.percent, window.label))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `sources`, `types`, `files`: each section's title, then its rows indented by their depth.
pub fn list(report: &ListReport) -> String {
    if let Some(empty) = &report.empty {
        return empty.clone();
    }
    let rows: Vec<Row> = report
        .sections
        .iter()
        .flat_map(|section| &section.rows)
        .map(|row| Row {
            label: format!("{}{}", indent(row.depth), row.name),
            detail: row.detail.clone(),
            figure: row.figure.clone(),
        })
        .collect();
    let mut lines = columns(&rows).into_iter();
    let mut out = Vec::new();
    for section in &report.sections {
        let title = section.title.as_deref().unwrap_or("By cost");
        out.push(match &section.note {
            Some(note) => format!("{title} · {note}"),
            None => title.to_string(),
        });
        out.extend(lines.by_ref().take(section.rows.len()));
    }
    out.join("\n")
}

/// `item`, `file`: the title, what it is, its cost, the description and the properties.
pub fn item(report: &ItemReport) -> String {
    let mut out = vec![report.title.clone()];
    let what: Vec<&str> = [Some(report.kind.as_str()), report.source.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    out.push(what.join(" · "));
    if let Some(path) = &report.display_path {
        out.push(path.clone());
    }
    let cost: Vec<String> = [
        report
            .every_session
            .as_ref()
            .map(|c| format!("{c} every session")),
        report.when_used.as_ref().map(|c| format!("{c} when used")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !cost.is_empty() {
        out.push(cost.join(" · "));
    }
    out.extend(report.state.clone());
    out.extend(report.notice.clone());
    if let Some(description) = &report.description {
        out.push(String::new());
        out.push(description.clone());
    }
    if !report.properties.is_empty() {
        out.push(String::new());
        let label = report
            .properties
            .iter()
            .map(|p| width(&property_label(p.group.as_deref(), &p.label)))
            .max()
            .unwrap_or(0);
        out.extend(report.properties.iter().map(|p| {
            format!(
                "{}  {}",
                pad(&property_label(p.group.as_deref(), &p.label), label),
                p.value
            )
        }));
    }
    out.join("\n")
}

fn property_label(group: Option<&str>, label: &str) -> String {
    match group {
        Some(group) => format!("{group} › {label}:"),
        None => format!("{label}:"),
    }
}

fn line_row(line: &LineReport, depth: u32) -> Row {
    Row {
        label: format!("{}{}", indent(depth), line.label),
        detail: line.detail.clone(),
        figure: line.amount.clone(),
    }
}

/// `session`: the total, then each block with its lines below it.
pub fn session(report: &SessionReport) -> String {
    let mut head = format!("A new session starts with {}", report.total);
    if !report.windows.is_empty() {
        head.push_str(&format!(" ({})", window_text(&report.windows)));
    }
    let rows: Vec<Row> = report
        .blocks
        .iter()
        .flat_map(|block| {
            std::iter::once(Row {
                label: format!("{INDENT}{}", block.title),
                detail: block.subtitle.clone(),
                figure: block.amount.clone(),
            })
            .chain(
                block
                    .lines
                    .iter()
                    .map(|line| line_row(line, line.depth + 1)),
            )
        })
        .collect();
    std::iter::once(head)
        .chain(columns(&rows))
        .collect::<Vec<_>>()
        .join("\n")
}

fn tone_mark(tone: InsightTone) -> &'static str {
    match tone {
        InsightTone::Attention => "!",
        InsightTone::Info => "·",
        InsightTone::Fine => "✓",
    }
}

/// `environment`: profile and project, the totals, what is worth a look and the breakdown by category.
pub fn environment(report: &EnvironmentReport) -> String {
    let project = report.project.as_ref().map_or_else(
        || "no project".to_string(),
        |name| format!("project {name}"),
    );
    let mut out = vec![
        format!("{} profile, {project}", report.profile),
        format!(
            "{} every session, {} when used",
            report.every_session, report.when_used
        ),
    ];
    if !report.windows.is_empty() {
        out.push(format!("Context window: {}", window_text(&report.windows)));
    }
    out.push(format!("Model: {}", report.model));
    if !report.insights.is_empty() {
        out.push(String::new());
        out.push("Worth a look".into());
        out.extend(
            report
                .insights
                .iter()
                .map(|insight| format!("{INDENT}{} {}", tone_mark(insight.tone), insight.text)),
        );
    }
    if !report.breakdown.is_empty() {
        out.push(String::new());
        out.push("Every session".into());
        let rows: Vec<Row> = report
            .breakdown
            .iter()
            .flat_map(|category| {
                std::iter::once(Row {
                    label: format!("{INDENT}{} ({})", category.label, category.percent),
                    detail: String::new(),
                    figure: category.amount.clone(),
                })
                .chain(category.items.iter().map(|item| line_row(item, 1)))
            })
            .collect();
        out.extend(columns(&rows));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::cli::report::{
        BlockReport, CategoryReport, InsightReport, PropertyReport, RowReport, SectionReport,
    };
    use crate::list::RowKind;
    use crate::store::ui::SidebarMode;

    fn spaces(count: usize) -> String {
        " ".repeat(count)
    }

    fn row(name: &str, detail: &str, depth: u32, figure: &str) -> RowReport {
        RowReport {
            id: name.into(),
            kind: RowKind::Item,
            name: name.into(),
            detail: detail.into(),
            depth,
            figure: figure.into(),
            path: None,
            dimmed: false,
        }
    }

    fn list_report(sections: Vec<SectionReport>, empty: Option<&str>) -> ListReport {
        ListReport {
            mode: SidebarMode::Sources,
            group: None,
            search: None,
            sections,
            empty: empty.map(String::from),
        }
    }

    fn line(label: &str, detail: &str, amount: &str, depth: u32) -> LineReport {
        LineReport {
            label: label.into(),
            detail: detail.into(),
            amount: amount.into(),
            depth,
        }
    }

    fn window(label: &str, percent: &str) -> WindowReport {
        WindowReport {
            label: label.into(),
            percent: percent.into(),
        }
    }

    #[test]
    fn an_empty_list_prints_only_why() {
        let report = list_report(
            vec![SectionReport {
                title: Some("User".into()),
                note: None,
                rows: vec![row("CLAUDE.md", "", 0, "200")],
            }],
            Some("No items here."),
        );

        assert_eq!(list(&report), "No items here.");
    }

    #[test]
    fn a_list_prints_section_titles_with_notes_and_rows_indented_by_depth_with_right_aligned_figures()
     {
        let report = list_report(
            vec![
                SectionReport {
                    title: Some("User".into()),
                    note: Some("~/.claude".into()),
                    rows: vec![
                        row("Release notes", "release-notes", 0, "30"),
                        row("docs/glossary.md", "glossary.md", 1, "120"),
                    ],
                },
                SectionReport {
                    title: None,
                    note: None,
                    rows: vec![row("Concise", "", 0, "5")],
                },
            ],
            None,
        );

        let expected = [
            "User · ~/.claude".to_string(),
            format!("  Release notes{}30  release-notes", spaces(8)),
            "    docs/glossary.md  120  glossary.md".to_string(),
            "By cost".to_string(),
            format!("  Concise{}5", spaces(15)),
        ]
        .join("\n");
        assert_eq!(list(&report), expected);
    }

    fn item_report() -> ItemReport {
        ItemReport {
            id: "project/skill/release-notes".into(),
            title: "Release notes".into(),
            kind: "Skill".into(),
            source: Some("Project".into()),
            slug: Some("release-notes".into()),
            description: Some("Drafts release notes".into()),
            notice: None,
            state: Some("Shadowed by Release notes (User)".into()),
            path: Some(PathBuf::from(
                "/w/shop/.claude/skills/release-notes/SKILL.md",
            )),
            display_path: Some("~/shop/.claude/skills/release-notes/SKILL.md".into()),
            every_session: Some("≈ 30".into()),
            when_used: Some("+1.2k".into()),
            read_only: false,
            edit_blocked: None,
            properties: vec![
                PropertyReport {
                    group: None,
                    label: "Model".into(),
                    value: "opus".into(),
                },
                PropertyReport {
                    group: Some("Server".into()),
                    label: "Command".into(),
                    value: "node".into(),
                },
            ],
        }
    }

    #[test]
    fn an_item_prints_what_it_is_its_cost_the_description_and_aligned_properties() {
        let expected = [
            "Release notes".to_string(),
            "Skill · Project".to_string(),
            "~/shop/.claude/skills/release-notes/SKILL.md".to_string(),
            "≈ 30 every session · +1.2k when used".to_string(),
            "Shadowed by Release notes (User)".to_string(),
            String::new(),
            "Drafts release notes".to_string(),
            String::new(),
            format!("Model:{}opus", spaces(13)),
            "Server › Command:  node".to_string(),
        ]
        .join("\n");

        assert_eq!(item(&item_report()), expected);
    }

    #[test]
    fn an_item_leaves_out_what_it_does_not_have() {
        let bare = ItemReport {
            source: None,
            description: None,
            state: None,
            display_path: None,
            every_session: None,
            when_used: None,
            properties: Vec::new(),
            ..item_report()
        };

        assert_eq!(item(&bare), "Release notes\nSkill");
    }

    #[test]
    fn an_item_with_one_cost_prints_only_that_one_and_a_notice_follows_the_state() {
        let report = ItemReport {
            every_session: None,
            notice: Some("Commands merge into skills".into()),
            properties: Vec::new(),
            description: None,
            ..item_report()
        };

        let expected = [
            "Release notes",
            "Skill · Project",
            "~/shop/.claude/skills/release-notes/SKILL.md",
            "+1.2k when used",
            "Shadowed by Release notes (User)",
            "Commands merge into skills",
        ]
        .join("\n");
        assert_eq!(item(&report), expected);
    }

    #[test]
    fn a_session_prints_the_total_with_its_windows_then_blocks_with_their_lines() {
        let report = SessionReport {
            tokens: 12_000,
            total: "≈ 12k".into(),
            windows: vec![window("200k", "6%"), window("1M", "1%")],
            warning: false,
            blocks: vec![
                BlockReport {
                    key: "core".into(),
                    title: "Claude Code core".into(),
                    subtitle: "System prompt and tools".into(),
                    tokens: 10_000,
                    amount: "≈ 10k".into(),
                    lines: Vec::new(),
                },
                BlockReport {
                    key: "user/claude-md/CLAUDE.md".into(),
                    title: "CLAUDE.md".into(),
                    subtitle: "User".into(),
                    tokens: 1_200,
                    amount: "≈ 1.2k".into(),
                    lines: vec![line("docs/a.md", "a.md", "420", 0)],
                },
            ],
        };

        let expected = [
            "A new session starts with ≈ 12k (6% of 200k, 1% of 1M)".to_string(),
            "  Claude Code core   ≈ 10k  System prompt and tools".to_string(),
            format!("  CLAUDE.md{}≈ 1.2k  User", spaces(9)),
            format!("    docs/a.md{}420  a.md", spaces(10)),
        ]
        .join("\n");
        assert_eq!(session(&report), expected);
    }

    #[test]
    fn a_session_without_windows_or_blocks_prints_only_the_total() {
        let report = SessionReport {
            tokens: 0,
            total: "≈ 0".into(),
            windows: Vec::new(),
            warning: false,
            blocks: Vec::new(),
        };

        assert_eq!(session(&report), "A new session starts with ≈ 0");
    }

    fn environment_report() -> EnvironmentReport {
        EnvironmentReport {
            profile: "Work".into(),
            profile_path: PathBuf::from("/w/home/.claude-work"),
            project: Some("northwind-notes".into()),
            project_path: Some(PathBuf::from("/w/projects/northwind-notes")),
            every_session: "≈ 18k".into(),
            when_used: "+3k".into(),
            windows: vec![window("200k", "9%")],
            model: "opus".into(),
            warning: false,
            insights: vec![
                InsightReport {
                    tone: InsightTone::Attention,
                    text: "A file is large".into(),
                },
                InsightReport {
                    tone: InsightTone::Info,
                    text: "Two skills share a name".into(),
                },
                InsightReport {
                    tone: InsightTone::Fine,
                    text: "Descriptions are short".into(),
                },
            ],
            breakdown: vec![CategoryReport {
                label: "Rules".into(),
                tokens: 1_800,
                amount: "1.8k".into(),
                percent: "10%".into(),
                items: vec![line("commit-messages", "User", "900", 0)],
            }],
        }
    }

    #[test]
    fn an_environment_prints_totals_insights_with_tone_marks_and_the_breakdown() {
        let expected = [
            "Work profile, project northwind-notes".to_string(),
            "≈ 18k every session, +3k when used".to_string(),
            "Context window: 9% of 200k".to_string(),
            "Model: opus".to_string(),
            String::new(),
            "Worth a look".to_string(),
            "  ! A file is large".to_string(),
            "  · Two skills share a name".to_string(),
            "  ✓ Descriptions are short".to_string(),
            String::new(),
            "Every session".to_string(),
            format!("  Rules (10%){}1.8k", spaces(8)),
            "    commit-messages   900  User".to_string(),
        ]
        .join("\n");

        assert_eq!(environment(&environment_report()), expected);
    }

    #[test]
    fn an_environment_without_a_project_windows_insights_or_breakdown_prints_the_head_only() {
        let report = EnvironmentReport {
            profile: "Default".into(),
            project: None,
            project_path: None,
            windows: Vec::new(),
            insights: Vec::new(),
            breakdown: Vec::new(),
            ..environment_report()
        };

        let expected = [
            "Default profile, no project",
            "≈ 18k every session, +3k when used",
            "Model: opus",
        ]
        .join("\n");
        assert_eq!(environment(&report), expected);
    }
}
