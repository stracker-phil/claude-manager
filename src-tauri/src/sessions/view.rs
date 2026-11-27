//! The Sessions page's past sessions: the list rows, and one session to read with what it started with (measured
//! from its log) and the context panel it had.

use chrono::{DateTime, Datelike, Duration, Local};
use serde::Serialize;
use ts_rs::TS;

use super::export::Heading;
use super::log::SessionLog;
use super::transcript::Transcript;
use super::turns::{TurnBlock, turns};
use crate::cost::{self, Budget, Category, Cost};
use crate::environment::Measure;
use crate::overview::{ContextPanel, DonutSegment, context_panel, donut_of};
use crate::scan::ItemType;

/// How long Claude Code keeps a session log without `cleanupPeriodDays`.
pub const DEFAULT_KEPT_DAYS: i64 = 30;
/// A century: a larger `cleanupPeriodDays` means "never", and dates can't be counted that far.
const MAX_KEPT_DAYS: f64 = 36_500.0;

/// How long Claude Code keeps session logs: `cleanupPeriodDays` (whole days, at least one), else the default.
pub fn kept_days(cleanup_period_days: Option<f64>) -> i64 {
    cleanup_period_days
        .filter(|days| *days >= 1.0)
        .map_or(DEFAULT_KEPT_DAYS, |days| days.min(MAX_KEPT_DAYS) as i64)
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionList {
    /// The open project's past sessions (any folder's without one), newest first.
    pub rows: Vec<SessionRow>,
    /// How long Claude Code keeps session logs, as the page says it.
    pub kept: String,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    /// The log's name, which `claude --resume` takes.
    pub id: String,
    /// Claude Code's title, else the first prompt.
    pub title: String,
    /// `Today, 14:02 · 34 min · claude-opus-5-5`.
    pub subtitle: String,
    /// `31k → 236k`: what it started with and the fullest it got.
    pub amount: String,
    /// `Compacted once`, `main`; empty when there's nothing to say.
    pub note: String,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionDetail {
    pub id: String,
    pub title: String,
    /// `Today, 14:02 · 34 min`.
    pub when: String,
    pub facts: Vec<SessionFact>,
    /// What the first request carried, by category, the core first; empty when the log doesn't show it.
    pub start: Vec<StartRow>,
    /// `≈ 31k`.
    pub start_total: String,
    pub turns: Vec<TurnBlock>,
    /// `412 earlier entries are left out.`
    pub left_out: Option<String>,
    /// The sidebar's donut and panel while the session is selected.
    pub donut: Vec<DonutSegment>,
    pub panel: ContextPanel,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionFact {
    pub label: String,
    pub value: String,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct StartRow {
    pub category: Category,
    pub label: String,
    /// `≈ 4.2k`.
    pub amount: String,
}

/// The list rows of `logs` (id and summary, newest first).
pub fn session_list(
    logs: &[(String, &SessionLog)],
    kept_days: i64,
    now: DateTime<Local>,
) -> SessionList {
    SessionList {
        rows: logs.iter().map(|(id, log)| row(id, log, now)).collect(),
        kept: format!("Claude Code keeps session logs for {kept_days} days."),
    }
}

fn row(id: &str, log: &SessionLog, now: DateTime<Local>) -> SessionRow {
    SessionRow {
        id: id.into(),
        title: title(log),
        subtitle: join_present([when(log, now), log.model.clone().unwrap_or_default()]),
        amount: amount(log),
        note: join_present([
            compactions(log.compactions),
            log.branch.clone().unwrap_or_default(),
        ]),
    }
}

/// The parts that say something, joined with ` · `.
fn join_present(parts: [String; 2]) -> String {
    parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn title(log: &SessionLog) -> String {
    log.title
        .clone()
        .or_else(|| {
            log.first_prompt
                .as_deref()
                .and_then(|prompt| prompt.lines().next())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "Untitled session".into())
}

/// `31k → 236k`, `236k` when the start is unknown.
fn amount(log: &SessionLog) -> String {
    match log.start_tokens {
        Some(start) if log.peak_tokens > start => format!(
            "{} → {}",
            cost::compact(start),
            cost::compact(log.peak_tokens)
        ),
        Some(start) => cost::compact(start),
        None if log.peak_tokens > 0 => cost::compact(log.peak_tokens),
        None => String::new(),
    }
}

fn compactions(count: u32) -> String {
    match count {
        0 => String::new(),
        1 => "Compacted once".into(),
        n => format!("Compacted {n}×"),
    }
}

fn parse(timestamp: Option<&str>) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(timestamp?)
        .ok()
        .map(|time| time.with_timezone(&Local))
}

/// `Today, 14:02 · 34 min`.
fn when(log: &SessionLog, now: DateTime<Local>) -> String {
    let Some(started) = parse(log.started.as_deref()) else {
        return String::new();
    };
    let day = match (now.date_naive() - started.date_naive()).num_days() {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        _ if started.year() == now.year() => started.format("%b %-d").to_string(),
        _ => started.format("%b %-d, %Y").to_string(),
    };
    let length = parse(log.ended.as_deref())
        .map(|ended| ended - started)
        .filter(|length| *length >= Duration::minutes(1))
        .map(|length| {
            let minutes = length.num_minutes();
            if minutes < 60 {
                format!(" · {minutes} min")
            } else {
                format!(" · {} h {} min", minutes / 60, minutes % 60)
            }
        })
        .unwrap_or_default();
    format!("{day}, {}{length}", started.format("%H:%M"))
}

/// A past session to read: `large_window` tells whether a recent session on its model needed the large window.
pub fn session_detail(
    id: &str,
    log: &SessionLog,
    transcript: Transcript,
    large_window: bool,
    kept_days: i64,
    budget: &Budget,
    now: DateTime<Local>,
) -> SessionDetail {
    let carried = log
        .start_tokens
        .map(|start| start.saturating_sub(log.prompt_tokens));
    let core = carried.map_or(budget.core_tokens, |start| {
        start.saturating_sub(transcript.start.total())
    });
    // Without a measured start the parts would sit beside a core from Settings; the panel then shows the core alone.
    let measured_parts = if carried.is_some() {
        transcript.start.tokens.as_slice()
    } else {
        &[]
    };
    let parts = measured_parts
        .iter()
        .map(|(category, tokens)| (item_type_of(*category), Cost::every_session(*tokens)));
    let totals = cost::totals(parts, core);
    let measure = Measure::for_session(
        log.model.as_deref(),
        log.peak_tokens,
        large_window,
        core,
        budget,
    );
    let totals = totals.within(budget, measure.window);
    let start = if carried.is_some() {
        totals
            .categories
            .iter()
            .filter(|total| total.tokens > 0)
            .map(|total| StartRow {
                category: total.category,
                label: total.label.clone(),
                amount: cost::format_tokens(total.tokens),
            })
            .collect()
    } else {
        Vec::new()
    };
    let kept_until = parse(log.ended.as_deref()).map(|ended| ended + Duration::days(kept_days));
    let mut facts = vec![
        fact(
            "Model",
            log.model.clone().unwrap_or_else(|| "Unknown".into()),
        ),
        fact("Context", amount(log)),
        fact("Prompts", log.prompts.to_string()),
    ];
    if log.compactions > 0 {
        facts.push(fact("Compactions", log.compactions.to_string()));
    }
    if let Some(branch) = &log.branch {
        facts.push(fact("Branch", branch.clone()));
    }
    if let Some(until) = kept_until.filter(|until| *until > now) {
        facts.push(fact("Kept until", until.format("%b %-d").to_string()));
    }
    SessionDetail {
        id: id.into(),
        title: title(log),
        when: when(log, now),
        facts,
        start,
        start_total: carried.map(cost::format_tokens).unwrap_or_default(),
        left_out: (transcript.left_out > 0)
            .then(|| format!("{} earlier entries are left out.", transcript.left_out)),
        turns: turns(transcript.entries),
        donut: if carried.is_some() {
            donut_of(&totals)
        } else {
            Vec::new()
        },
        panel: context_panel(&totals, &measure),
    }
}

/// What an export shows above the turns: the title, and the day it started and its model.
pub fn heading(log: &SessionLog) -> Heading {
    let day = parse(log.started.as_deref())
        .map(|started| started.format("%b %-d, %Y").to_string())
        .unwrap_or_default();
    Heading {
        title: title(log),
        meta: join_present([day, log.model.clone().unwrap_or_default()]),
    }
}

fn fact(label: &str, value: String) -> SessionFact {
    SessionFact {
        label: label.into(),
        value,
    }
}

/// An item type that counts in `category`, to total a session's measured parts.
fn item_type_of(category: Category) -> ItemType {
    match category {
        Category::Core | Category::ContextFiles => ItemType::ClaudeMd,
        Category::Memory => ItemType::MemoryNote,
        Category::Skills => ItemType::Skill,
        Category::Agents => ItemType::Agent,
        Category::OutputStyle => ItemType::OutputStyle,
        Category::Mcp => ItemType::McpServer,
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;
    use crate::sessions::transcript::{StartParts, TranscriptEntry};

    const OPUS: &str = "claude-opus-5-5";

    fn local(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .unwrap()
    }

    fn now() -> DateTime<Local> {
        local(2026, 11, 18, 16, 0)
    }

    fn stamp(time: DateTime<Local>) -> Option<String> {
        Some(time.to_rfc3339())
    }

    fn budget() -> Budget {
        Budget::from(16_000)
    }

    /// The flaky-test session: 27k at its start, 236k at its fullest, compacted once, an hour long.
    fn flaky() -> SessionLog {
        SessionLog {
            title: Some("Fix the flaky sync test".into()),
            first_prompt: Some("The sync test fails every few runs.".into()),
            started: stamp(local(2026, 11, 16, 9, 0)),
            ended: stamp(local(2026, 11, 16, 10, 0)),
            model: Some(OPUS.into()),
            branch: Some("fix/sync-test".into()),
            start_tokens: Some(27_000),
            prompt_tokens: 15,
            listed_tokens: 0,
            peak_tokens: 236_000,
            compactions: 1,
            prompts: 3,
            answers: 5,
        }
    }

    fn row_of(log: &SessionLog) -> SessionRow {
        session_list(&[("2a3b4c5d".to_string(), log)], 30, now())
            .rows
            .remove(0)
    }

    fn started_at(started: DateTime<Local>, minutes: i64) -> SessionLog {
        SessionLog {
            started: stamp(started),
            ended: stamp(started + Duration::minutes(minutes)),
            model: Some(OPUS.into()),
            ..SessionLog::default()
        }
    }

    fn parts(tokens: &[(Category, u32)]) -> Transcript {
        Transcript {
            start: StartParts {
                tokens: tokens.to_vec(),
            },
            ..Transcript::default()
        }
    }

    fn detail_of(log: &SessionLog, transcript: Transcript, large_window: bool) -> SessionDetail {
        session_detail(
            "2a3b4c5d",
            log,
            transcript,
            large_window,
            30,
            &budget(),
            now(),
        )
    }

    fn facts(detail: &SessionDetail) -> Vec<(&str, &str)> {
        detail
            .facts
            .iter()
            .map(|fact| (fact.label.as_str(), fact.value.as_str()))
            .collect()
    }

    fn start_rows(detail: &SessionDetail) -> Vec<(Category, &str, &str)> {
        detail
            .start
            .iter()
            .map(|row| (row.category, row.label.as_str(), row.amount.as_str()))
            .collect()
    }

    #[test]
    fn the_list_keeps_the_order_it_is_given_and_says_how_long_logs_are_kept() {
        let first = flaky();
        let second = started_at(local(2026, 11, 12, 10, 0), 5);

        let list = session_list(&[("aa".into(), &first), ("bb".into(), &second)], 90, now());

        assert_eq!(
            list.rows
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["aa", "bb"]
        );
        assert_eq!(list.kept, "Claude Code keeps session logs for 90 days.");
    }

    #[test]
    fn an_empty_list_has_no_rows() {
        assert_eq!(session_list(&[], 30, now()).rows, Vec::new());
    }

    #[test]
    fn a_row_shows_the_title_the_time_the_length_the_model_the_context_and_a_note() {
        let log = SessionLog {
            started: stamp(local(2026, 11, 18, 14, 2)),
            ended: stamp(local(2026, 11, 18, 14, 36)),
            ..flaky()
        };

        assert_eq!(
            row_of(&log),
            SessionRow {
                id: "2a3b4c5d".into(),
                title: "Fix the flaky sync test".into(),
                subtitle: "Today, 14:02 · 34 min · claude-opus-5-5".into(),
                amount: "27k → 236k".into(),
                note: "Compacted once · fix/sync-test".into(),
            }
        );
    }

    #[test]
    fn the_day_reads_today_yesterday_a_date_or_a_date_with_the_year() {
        for (started, expected) in [
            (local(2026, 11, 18, 0, 5), "Today, 00:05"),
            (local(2026, 11, 17, 23, 55), "Yesterday, 23:55"),
            (local(2026, 11, 12, 10, 0), "Nov 12, 10:00"),
            (local(2026, 1, 3, 8, 30), "Jan 3, 08:30"),
            (local(2025, 12, 30, 10, 0), "Dec 30, 2025, 10:00"),
        ] {
            let log = SessionLog {
                model: None,
                ended: None,
                ..started_at(started, 0)
            };

            assert_eq!(row_of(&log).subtitle, expected, "{started}");
        }
    }

    #[test]
    fn the_length_shows_from_a_minute_in_minutes_then_in_hours_and_minutes() {
        for (minutes, expected) in [
            (0, "Today, 14:02 · claude-opus-5-5"),
            (1, "Today, 14:02 · 1 min · claude-opus-5-5"),
            (59, "Today, 14:02 · 59 min · claude-opus-5-5"),
            (60, "Today, 14:02 · 1 h 0 min · claude-opus-5-5"),
            (125, "Today, 14:02 · 2 h 5 min · claude-opus-5-5"),
        ] {
            let log = started_at(local(2026, 11, 18, 14, 2), minutes);

            assert_eq!(row_of(&log).subtitle, expected, "{minutes} min");
        }
    }

    #[test]
    fn a_log_without_a_start_or_a_model_has_the_parts_it_has() {
        let neither = SessionLog::default();
        let model_only = SessionLog {
            model: Some(OPUS.into()),
            ..SessionLog::default()
        };
        let garbled = SessionLog {
            started: Some("last Tuesday".into()),
            ..model_only.clone()
        };

        assert_eq!(row_of(&neither).subtitle, "");
        assert_eq!(row_of(&model_only).subtitle, OPUS);
        assert_eq!(row_of(&garbled).subtitle, OPUS);
    }

    #[test]
    fn the_title_is_claude_codes_then_the_first_line_of_the_first_prompt_then_a_placeholder() {
        let titled = flaky();
        let prompted = SessionLog {
            title: None,
            first_prompt: Some("Rename the export command.\nKeep the shortcut.".into()),
            ..SessionLog::default()
        };
        let neither = SessionLog::default();

        assert_eq!(row_of(&titled).title, "Fix the flaky sync test");
        assert_eq!(row_of(&prompted).title, "Rename the export command.");
        assert_eq!(row_of(&neither).title, "Untitled session");
    }

    #[test]
    fn the_amount_shows_the_start_and_the_peak_when_they_differ() {
        for (start_tokens, peak_tokens, expected) in [
            (Some(27_000), 236_000, "27k → 236k"),
            (Some(27_000), 27_000, "27k"),
            (Some(27_000), 20_000, "27k"),
            (Some(27_000), 0, "27k"),
            (None, 236_000, "236k"),
            (None, 0, ""),
        ] {
            let log = SessionLog {
                start_tokens,
                peak_tokens,
                ..SessionLog::default()
            };

            assert_eq!(
                row_of(&log).amount,
                expected,
                "{start_tokens:?} {peak_tokens}"
            );
        }
    }

    #[test]
    fn the_note_names_the_compactions_and_the_branch() {
        for (compactions, branch, expected) in [
            (0, None, ""),
            (0, Some("main"), "main"),
            (1, None, "Compacted once"),
            (2, Some("main"), "Compacted 2× · main"),
            (5, None, "Compacted 5×"),
        ] {
            let log = SessionLog {
                compactions,
                branch: branch.map(String::from),
                ..SessionLog::default()
            };

            assert_eq!(row_of(&log).note, expected, "{compactions} {branch:?}");
        }
    }

    #[test]
    fn a_list_serializes_with_the_names_the_page_reads() {
        let list = session_list(&[("2a3b4c5d".into(), &flaky())], 30, now());

        assert_eq!(
            serde_json::to_value(&list).unwrap(),
            json!({
                "rows": [{
                    "id": "2a3b4c5d",
                    "title": "Fix the flaky sync test",
                    "subtitle": "Nov 16, 09:00 · 1 h 0 min · claude-opus-5-5",
                    "amount": "27k → 236k",
                    "note": "Compacted once · fix/sync-test",
                }],
                "kept": "Claude Code keeps session logs for 30 days.",
            })
        );
    }

    #[test]
    fn a_detail_lists_the_facts_of_the_session() {
        let detail = detail_of(&flaky(), Transcript::default(), false);

        assert_eq!(detail.id, "2a3b4c5d");
        assert_eq!(detail.title, "Fix the flaky sync test");
        assert_eq!(detail.when, "Nov 16, 09:00 · 1 h 0 min");
        assert_eq!(
            facts(&detail),
            [
                ("Model", "claude-opus-5-5"),
                ("Context", "27k → 236k"),
                ("Prompts", "3"),
                ("Compactions", "1"),
                ("Branch", "fix/sync-test"),
                ("Kept until", "Dec 16"),
            ]
        );
    }

    #[test]
    fn a_session_without_compactions_a_branch_or_a_model_leaves_those_facts_out_or_unknown() {
        let log = SessionLog {
            compactions: 0,
            branch: None,
            model: None,
            ended: stamp(local(2025, 1, 5, 10, 0)),
            ..flaky()
        };

        let detail = detail_of(&log, Transcript::default(), false);

        assert_eq!(
            facts(&detail),
            [
                ("Model", "Unknown"),
                ("Context", "27k → 236k"),
                ("Prompts", "3")
            ]
        );
    }

    #[test]
    fn the_kept_until_fact_shows_only_while_the_log_is_still_kept() {
        for (ended, kept_days, expected) in [
            (local(2026, 11, 16, 10, 0), 30, Some("Dec 16")),
            (local(2026, 11, 16, 10, 0), 2, None),
            (local(2026, 11, 16, 10, 0), 3, Some("Nov 19")),
            (local(2026, 9, 1, 10, 0), 30, None),
        ] {
            let log = SessionLog {
                ended: stamp(ended),
                ..flaky()
            };

            let found = session_detail(
                "2a3b4c5d",
                &log,
                Transcript::default(),
                false,
                kept_days,
                &budget(),
                now(),
            );

            let kept = found
                .facts
                .iter()
                .find(|fact| fact.label == "Kept until")
                .map(|fact| fact.value.as_str());
            assert_eq!(kept, expected, "{ended} {kept_days}");
        }
    }

    #[test]
    fn the_start_is_the_first_request_less_the_prompt_by_category_with_the_core_first() {
        let transcript = parts(&[(Category::ContextFiles, 1_500), (Category::Skills, 500)]);

        let detail = detail_of(&flaky(), transcript, false);

        assert_eq!(
            start_rows(&detail),
            [
                (Category::Core, "Claude Code core", "≈ 25k"),
                (Category::ContextFiles, "Context files", "≈ 1.5k"),
                (Category::Skills, "Skills & commands", "≈ 500"),
            ]
        );
        assert_eq!(detail.start_total, "≈ 27k");
    }

    #[test]
    fn the_donut_follows_the_start_rows() {
        let transcript = parts(&[(Category::ContextFiles, 1_500), (Category::Skills, 500)]);

        let detail = detail_of(&flaky(), transcript, false);

        assert_eq!(
            detail
                .donut
                .iter()
                .map(|arc| (arc.category, arc.amount.as_str()))
                .collect::<Vec<_>>(),
            [
                (Category::Core, "25k"),
                (Category::ContextFiles, "1.5k"),
                (Category::Skills, "500"),
            ]
        );
        let last = detail.donut.last().unwrap();
        assert!((last.start + last.sweep - 1.0).abs() < 1e-9);
    }

    #[test]
    fn parts_larger_than_the_start_leave_no_core() {
        let log = SessionLog {
            start_tokens: Some(1_015),
            peak_tokens: 1_015,
            ..flaky()
        };
        let transcript = parts(&[(Category::ContextFiles, 2_000)]);

        let detail = detail_of(&log, transcript, false);

        assert_eq!(
            start_rows(&detail),
            [(Category::ContextFiles, "Context files", "≈ 2k")]
        );
    }

    #[test]
    fn a_session_that_started_without_parts_is_all_core() {
        let detail = detail_of(&flaky(), Transcript::default(), false);

        assert_eq!(
            start_rows(&detail),
            [(Category::Core, "Claude Code core", "≈ 27k")]
        );
        assert_eq!(detail.donut.len(), 1);
    }

    #[test]
    fn a_session_without_a_start_shows_no_start_rows_no_donut_and_the_core_from_the_settings() {
        let log = SessionLog {
            start_tokens: None,
            ..flaky()
        };
        let transcript = parts(&[(Category::Skills, 500)]);

        let detail = detail_of(&log, transcript, false);

        assert_eq!(detail.start, Vec::new());
        assert_eq!(detail.start_total, "");
        assert_eq!(detail.donut, Vec::new());
        assert_eq!(detail.facts[1].value, "236k");
        assert_eq!(detail.panel.bars.len(), 1);
    }

    #[test]
    fn the_panel_of_a_session_that_peaked_above_200k_is_the_1m_window_it_ran_with() {
        let detail = detail_of(&flaky(), Transcript::default(), false);

        assert_eq!(detail.panel.percent, "2.7%");
        assert_eq!(detail.panel.bars[0].label, "1M context");
        assert_eq!(
            detail.panel.model_line,
            "Model: claude-opus-5-5 · this session"
        );
        assert_eq!(
            detail.panel.window_note,
            "This session held more than 200k tokens, so it ran with the 1M window."
        );
    }

    #[test]
    fn the_panel_of_a_small_session_follows_a_recent_big_one_on_its_model_or_the_settings() {
        let log = SessionLog {
            peak_tokens: 30_000,
            ..flaky()
        };

        let on_large = detail_of(&log, Transcript::default(), true);
        let on_default = detail_of(&log, Transcript::default(), false);

        assert_eq!(on_large.panel.bars[0].label, "1M context");
        assert_eq!(
            on_large.panel.window_note,
            "A recent session on this model held more than 200k tokens, so it runs with the 1M window."
        );
        assert_eq!(on_default.panel.bars[0].label, "200k context");
        assert_eq!(on_default.panel.percent, "13%");
        assert_eq!(
            on_default.panel.window_note,
            "No recent session showed which window the model gets; Settings → Claude Code sets it."
        );
    }

    #[test]
    fn the_entries_come_through_and_the_left_out_count_is_said_only_when_there_is_one() {
        let entries = vec![
            TranscriptEntry::Prompt {
                text: "Commit it.".into(),
                time: "2026-11-16T09:50:00Z".into(),
            },
            TranscriptEntry::Compaction {
                amount: "236k".into(),
            },
        ];
        let long = Transcript {
            entries: entries.clone(),
            left_out: 412,
            ..Transcript::default()
        };
        let short = Transcript {
            entries: entries.clone(),
            ..Transcript::default()
        };

        let with_left_out = detail_of(&flaky(), long, false);
        let without = detail_of(&flaky(), short, false);

        let expected = vec![
            crate::sessions::turns::TurnBlock::Turn(crate::sessions::turns::Turn {
                prompt: Some("Commit it.".into()),
                time: "2026-11-16T09:50:00Z".into(),
                activity: String::new(),
                steps: Vec::new(),
                answer: None,
            }),
            crate::sessions::turns::TurnBlock::Compaction {
                amount: "236k".into(),
            },
        ];
        assert_eq!(with_left_out.turns, expected);
        assert_eq!(without.turns, expected);
        assert_eq!(
            with_left_out.left_out.as_deref(),
            Some("412 earlier entries are left out.")
        );
        assert_eq!(without.left_out, None);
    }

    #[test]
    fn logs_are_kept_for_the_cleanup_period_in_whole_days_else_for_30() {
        for (setting, expected) in [
            (Some(90.0), 90),
            (Some(1.0), 1),
            (Some(7.9), 7),
            (Some(0.5), 30),
            (Some(0.0), 30),
            (Some(-3.0), 30),
            (Some(f64::NAN), 30),
            (None, 30),
            (Some(36_500.0), 36_500),
            (Some(99_999_999.0), 36_500),
            (Some(f64::INFINITY), 36_500),
        ] {
            assert_eq!(super::kept_days(setting), expected, "{setting:?}");
        }
    }

    #[test]
    fn a_huge_cleanup_period_keeps_logs_for_a_century_without_failing() {
        let log = SessionLog {
            ended: stamp(local(2026, 11, 16, 10, 0)),
            ..flaky()
        };

        let detail = session_detail(
            "2a3b4c5d",
            &log,
            Transcript::default(),
            false,
            super::kept_days(Some(99_999_999.0)),
            &budget(),
            now(),
        );

        assert_eq!(
            facts(&detail).last().copied(),
            Some(("Kept until", "Oct 23"))
        );
    }

    #[test]
    fn a_detail_serializes_with_the_names_the_page_reads() {
        let value =
            serde_json::to_value(detail_of(&flaky(), Transcript::default(), false)).unwrap();

        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "donut",
                "facts",
                "id",
                "leftOut",
                "panel",
                "start",
                "startTotal",
                "title",
                "turns",
                "when"
            ]
        );
        assert_eq!(
            value["facts"][0],
            json!({ "label": "Model", "value": "claude-opus-5-5" })
        );
        assert_eq!(
            value["start"][0],
            json!({ "category": "core", "label": "Claude Code core", "amount": "≈ 27k" })
        );
        assert_eq!(value["leftOut"], serde_json::Value::Null);
    }

    #[test]
    fn the_heading_of_an_export_is_the_title_and_the_start_day_with_the_model() {
        assert_eq!(
            heading(&flaky()),
            Heading {
                title: "Fix the flaky sync test".into(),
                meta: "Nov 16, 2026 · claude-opus-5-5".into(),
            }
        );
    }

    #[test]
    fn the_heading_drops_the_parts_the_log_does_not_have() {
        let no_model = SessionLog {
            model: None,
            ..flaky()
        };
        let no_start = SessionLog {
            started: None,
            ..flaky()
        };
        let garbled_start = SessionLog {
            started: Some("last Tuesday".into()),
            ..flaky()
        };
        let neither = SessionLog {
            title: None,
            first_prompt: Some("Rename the export command.\nKeep the shortcut.".into()),
            started: None,
            model: None,
            ..flaky()
        };

        assert_eq!(heading(&no_model).meta, "Nov 16, 2026");
        assert_eq!(heading(&no_start).meta, OPUS);
        assert_eq!(heading(&garbled_start).meta, OPUS);
        assert_eq!(
            heading(&neither),
            Heading {
                title: "Rename the export command.".into(),
                meta: String::new(),
            }
        );
        assert_eq!(heading(&SessionLog::default()).title, "Untitled session");
    }
}
