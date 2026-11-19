//! A transcript as turns: one prompt and everything Claude did until the next prompt, summed up in one activity
//! line, with Claude's closing answer apart from the steps that led to it.

use std::collections::{BTreeMap, HashSet};

use chrono::DateTime;
use serde::Serialize;
use ts_rs::TS;

use super::transcript::TranscriptEntry;

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// `None` for what Claude did before the first prompt the transcript shows (a continued session).
    pub prompt: Option<String>,
    /// RFC 3339; empty without a prompt.
    pub time: String,
    /// `Read 6 files · edited 3 files · ran 4 commands · 1 min 40 s`; empty when there's nothing to sum up.
    pub activity: String,
    /// In-between answers and tool calls, in order; never a prompt or a compaction.
    pub steps: Vec<TranscriptEntry>,
    /// The answer the turn ends with; `None` when it ended in a tool call.
    pub answer: Option<String>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TurnBlock {
    Turn(Turn),
    Compaction {
        /// The context it held then: `236k`.
        amount: String,
    },
}

/// `entries` as turns; a compaction ends the turn it falls into and the rest continues as a turn without a prompt.
pub fn turns(entries: Vec<TranscriptEntry>) -> Vec<TurnBlock> {
    let mut blocks = Vec::new();
    let mut open: Option<Turn> = None;
    for entry in entries {
        let step = match entry {
            TranscriptEntry::Prompt { text, time } => {
                close(&mut open, &mut blocks);
                open = Some(Turn {
                    prompt: Some(text),
                    time,
                    ..empty_turn()
                });
                continue;
            }
            TranscriptEntry::Compaction { amount } => {
                close(&mut open, &mut blocks);
                blocks.push(TurnBlock::Compaction { amount });
                continue;
            }
            TranscriptEntry::Tool {
                mut name,
                summary,
                result,
            } => {
                name = tool_label(&name);
                TranscriptEntry::Tool {
                    name,
                    summary,
                    result,
                }
            }
            answer @ TranscriptEntry::Answer { .. } => answer,
        };
        open.get_or_insert_with(empty_turn).steps.push(step);
    }
    close(&mut open, &mut blocks);
    blocks
}

fn empty_turn() -> Turn {
    Turn {
        prompt: None,
        time: String::new(),
        activity: String::new(),
        steps: Vec::new(),
        answer: None,
    }
}

fn close(open: &mut Option<Turn>, blocks: &mut Vec<TurnBlock>) {
    let Some(mut turn) = open.take() else {
        return;
    };
    let ended = ended_at(&turn.steps).map(str::to_string);
    turn.answer = take_answer(&mut turn.steps);
    turn.activity = activity(&turn.steps, seconds_between(&turn.time, ended.as_deref()));
    blocks.push(TurnBlock::Turn(turn));
}

/// When the last answer among `steps` was written.
fn ended_at(steps: &[TranscriptEntry]) -> Option<&str> {
    steps.iter().rev().find_map(|step| match step {
        TranscriptEntry::Answer { time, .. } => Some(time.as_str()),
        _ => None,
    })
}

/// The answer `steps` end with, taken out of them.
fn take_answer(steps: &mut Vec<TranscriptEntry>) -> Option<String> {
    if !matches!(steps.last(), Some(TranscriptEntry::Answer { .. })) {
        return None;
    }
    match steps.pop() {
        Some(TranscriptEntry::Answer { text, .. }) => Some(text),
        _ => None,
    }
}

/// `mcp__tracker__create_issue` reads `tracker › create_issue`; other tools keep their name.
pub fn tool_label(name: &str) -> String {
    match name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
    {
        Some((server, tool)) => format!("{server} › {tool}"),
        None => name.into(),
    }
}

fn seconds_between(started: &str, ended: Option<&str>) -> Option<i64> {
    let started = DateTime::parse_from_rfc3339(started).ok()?;
    let ended = DateTime::parse_from_rfc3339(ended?).ok()?;
    Some((ended - started).num_seconds()).filter(|seconds| *seconds > 0)
}

/// Declared in the order the activity line names the kinds of work.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Work {
    Read,
    Edit,
    Command,
    Search,
    Web,
    Agent,
    Mcp,
    Other,
}

fn work(label: &str) -> Work {
    match label {
        "Read" | "NotebookRead" => Work::Read,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => Work::Edit,
        "Bash" | "BashOutput" | "PowerShell" => Work::Command,
        "Grep" | "Glob" | "LS" => Work::Search,
        "WebFetch" | "WebSearch" => Work::Web,
        "Agent" | "Task" => Work::Agent,
        _ if label.contains(" › ") => Work::Mcp,
        _ => Work::Other,
    }
}

/// What the steps did, counted by kind (files read or edited count once each), and how long the turn took.
fn activity(steps: &[TranscriptEntry], seconds: Option<i64>) -> String {
    let mut calls: BTreeMap<Work, usize> = BTreeMap::new();
    let mut files: HashSet<(Work, &str)> = HashSet::new();
    for step in steps {
        let TranscriptEntry::Tool { name, summary, .. } = step else {
            continue;
        };
        let kind = work(name);
        let per_file = matches!(kind, Work::Read | Work::Edit);
        if !per_file || files.insert((kind, summary.as_str())) {
            *calls.entry(kind).or_default() += 1;
        }
    }
    let mut parts: Vec<String> = calls
        .into_iter()
        .map(|(kind, count)| phrase(kind, count))
        .collect();
    parts.extend(seconds.map(duration));
    sentence_case(&parts.join(" · "))
}

fn sentence_case(line: &str) -> String {
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn phrase(kind: Work, count: usize) -> String {
    let plural = |one: &'static str, many: &'static str| if count == 1 { one } else { many };
    match kind {
        Work::Read => format!("read {count} {}", plural("file", "files")),
        Work::Edit => format!("edited {count} {}", plural("file", "files")),
        Work::Command => format!("ran {count} {}", plural("command", "commands")),
        Work::Search => format!("{count} {}", plural("search", "searches")),
        Work::Web => format!("{count} web {}", plural("lookup", "lookups")),
        Work::Agent => format!("{count} {}", plural("agent", "agents")),
        Work::Mcp => format!("{count} MCP {}", plural("call", "calls")),
        Work::Other => format!("{count} other {}", plural("step", "steps")),
    }
}

/// `40 s`, `4 min 12 s`, `34 min`, `1 h 5 min`.
fn duration(seconds: i64) -> String {
    let minutes = seconds / 60;
    match minutes {
        0 => format!("{seconds} s"),
        1..10 if seconds % 60 > 0 => format!("{minutes} min {} s", seconds % 60),
        1..60 => format!("{minutes} min"),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(seconds: u32) -> String {
        format!(
            "2026-11-10T{:02}:{:02}:{:02}Z",
            9 + seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    }

    fn prompt(text: &str, seconds: u32) -> TranscriptEntry {
        TranscriptEntry::Prompt {
            text: text.into(),
            time: at(seconds),
        }
    }

    fn answer(text: &str, seconds: u32) -> TranscriptEntry {
        TranscriptEntry::Answer {
            text: text.into(),
            time: at(seconds),
        }
    }

    fn untimed_answer(text: &str) -> TranscriptEntry {
        TranscriptEntry::Answer {
            text: text.into(),
            time: String::new(),
        }
    }

    fn tool(name: &str, summary: &str) -> TranscriptEntry {
        TranscriptEntry::Tool {
            name: name.into(),
            summary: summary.into(),
            result: String::new(),
        }
    }

    fn compaction(amount: &str) -> TranscriptEntry {
        TranscriptEntry::Compaction {
            amount: amount.into(),
        }
    }

    fn only_turn(entries: Vec<TranscriptEntry>) -> Turn {
        match turns(entries).as_slice() {
            [TurnBlock::Turn(turn)] => turn.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn activity_of(entries: Vec<TranscriptEntry>) -> String {
        only_turn(entries).activity
    }

    #[test]
    fn no_entries_make_no_blocks() {
        assert_eq!(turns(Vec::new()), Vec::<TurnBlock>::new());
    }

    #[test]
    fn a_prompt_starts_a_turn_and_the_steps_after_it_belong_to_it() {
        let blocks = turns(vec![
            prompt("Fix the flaky test.", 0),
            tool("Grep", "setTimeout"),
            answer("Found a fixed wait.", 10),
            tool("Edit", "src/sync/queue.ts"),
            answer("Fixed it.", 30),
            prompt("Commit it.", 60),
            answer("Committed.", 70),
        ]);

        assert_eq!(
            blocks,
            vec![
                TurnBlock::Turn(Turn {
                    prompt: Some("Fix the flaky test.".into()),
                    time: at(0),
                    activity: "Edited 1 file · 1 search · 30 s".into(),
                    steps: vec![
                        tool("Grep", "setTimeout"),
                        answer("Found a fixed wait.", 10),
                        tool("Edit", "src/sync/queue.ts"),
                    ],
                    answer: Some("Fixed it.".into()),
                }),
                TurnBlock::Turn(Turn {
                    prompt: Some("Commit it.".into()),
                    time: at(60),
                    activity: "10 s".into(),
                    steps: Vec::new(),
                    answer: Some("Committed.".into()),
                }),
            ]
        );
    }

    #[test]
    fn a_turn_ending_in_a_tool_call_has_no_answer() {
        let turn = only_turn(vec![
            prompt("Run the tests.", 0),
            answer("Starting.", 5),
            tool("Bash", "cargo test"),
        ]);

        assert_eq!(turn.answer, None);
        assert_eq!(
            turn.steps,
            vec![answer("Starting.", 5), tool("Bash", "cargo test")]
        );
    }

    #[test]
    fn a_turn_with_only_a_prompt_has_no_steps_no_answer_and_no_activity() {
        assert_eq!(
            only_turn(vec![prompt("Hello.", 0)]),
            Turn {
                prompt: Some("Hello.".into()),
                time: at(0),
                activity: String::new(),
                steps: Vec::new(),
                answer: None,
            }
        );
    }

    #[test]
    fn what_comes_before_any_prompt_is_a_turn_without_prompt_or_time() {
        let turn = only_turn(vec![tool("Read", "a.ts"), untimed_answer("Continuing.")]);

        assert_eq!(
            turn,
            Turn {
                prompt: None,
                time: String::new(),
                activity: "Read 1 file".into(),
                steps: vec![tool("Read", "a.ts")],
                answer: Some("Continuing.".into()),
            }
        );
    }

    #[test]
    fn a_compaction_closes_the_open_turn_and_later_steps_form_a_turn_without_prompt() {
        let blocks = turns(vec![
            prompt("Refactor the queue.", 0),
            answer("Working on it.", 20),
            compaction("236k"),
            tool("Bash", "cargo test"),
            answer("All green.", 50),
            prompt("Thanks.", 60),
        ]);

        assert_eq!(
            blocks,
            vec![
                TurnBlock::Turn(Turn {
                    prompt: Some("Refactor the queue.".into()),
                    time: at(0),
                    activity: "20 s".into(),
                    steps: Vec::new(),
                    answer: Some("Working on it.".into()),
                }),
                TurnBlock::Compaction {
                    amount: "236k".into()
                },
                TurnBlock::Turn(Turn {
                    prompt: None,
                    time: String::new(),
                    activity: "Ran 1 command".into(),
                    steps: vec![tool("Bash", "cargo test")],
                    answer: Some("All green.".into()),
                }),
                TurnBlock::Turn(Turn {
                    prompt: Some("Thanks.".into()),
                    time: at(60),
                    activity: String::new(),
                    steps: Vec::new(),
                    answer: None,
                }),
            ]
        );
    }

    #[test]
    fn two_compactions_in_a_row_are_two_blocks() {
        assert_eq!(
            turns(vec![compaction("100k"), compaction("")]),
            vec![
                TurnBlock::Compaction {
                    amount: "100k".into()
                },
                TurnBlock::Compaction {
                    amount: String::new()
                },
            ]
        );
    }

    #[test]
    fn mcp_tool_names_read_as_server_and_tool() {
        for (name, expected) in [
            ("mcp__tracker__create_issue", "tracker › create_issue"),
            ("mcp__notes-index__search", "notes-index › search"),
            ("Read", "Read"),
            ("mcp__x", "mcp__x"),
            ("tracker__create_issue", "tracker__create_issue"),
        ] {
            assert_eq!(tool_label(name), expected, "{name}");
        }
    }

    #[test]
    fn steps_show_mcp_tool_names_as_server_and_tool() {
        let turn = only_turn(vec![
            prompt("File it.", 0),
            tool("mcp__tracker__create_issue", "Flaky sync test"),
        ]);

        assert_eq!(
            turn.steps,
            vec![tool("tracker › create_issue", "Flaky sync test")]
        );
        assert_eq!(turn.activity, "1 MCP call");
    }

    #[test]
    fn the_activity_names_each_kind_of_work_in_a_fixed_order() {
        let activity = activity_of(vec![
            tool("Foo", "x"),
            tool("mcp__tracker__create_issue", "a"),
            tool("Task", "review"),
            tool("WebSearch", "sync queue"),
            tool("Grep", "setTimeout"),
            tool("Bash", "ls"),
            tool("Edit", "a.ts"),
            tool("Read", "a.ts"),
        ]);

        assert_eq!(
            activity,
            "Read 1 file · edited 1 file · ran 1 command · 1 search · 1 web lookup · 1 agent · 1 MCP call · 1 other step"
        );
    }

    #[test]
    fn counts_are_plural_from_two_on() {
        let activity = activity_of(vec![
            tool("Bash", "ls"),
            tool("Bash", "pwd"),
            tool("Grep", "a"),
            tool("Glob", "*.ts"),
            tool("WebFetch", "https://example.com/a"),
            tool("WebFetch", "https://example.com/b"),
            tool("Agent", "one"),
            tool("Task", "two"),
            tool("mcp__a__b", ""),
            tool("mcp__a__c", ""),
            tool("Foo", ""),
            tool("Bar", ""),
        ]);

        assert_eq!(
            activity,
            "Ran 2 commands · 2 searches · 2 web lookups · 2 agents · 2 MCP calls · 2 other steps"
        );
    }

    #[test]
    fn reads_and_edits_count_each_file_once() {
        let activity = activity_of(vec![
            tool("Read", "a.ts"),
            tool("Read", "a.ts"),
            tool("Read", "b.ts"),
            tool("Edit", "a.ts"),
            tool("Write", "a.ts"),
            tool("MultiEdit", "a.ts"),
            tool("NotebookEdit", "n.ipynb"),
        ]);

        assert_eq!(activity, "Read 2 files · edited 2 files");
    }

    #[test]
    fn commands_and_searches_count_every_call() {
        assert_eq!(
            activity_of(vec![
                tool("Bash", "ls"),
                tool("Bash", "ls"),
                tool("Grep", "a"),
                tool("Grep", "a"),
            ]),
            "Ran 2 commands · 2 searches"
        );
    }

    #[test]
    fn the_duration_runs_from_the_prompt_to_the_last_answer_of_the_turn() {
        for (seconds, expected) in [
            (1, "1 s"),
            (40, "40 s"),
            (59, "59 s"),
            (60, "1 min"),
            (252, "4 min 12 s"),
            (540, "9 min"),
            (599, "9 min 59 s"),
            (600, "10 min"),
            (630, "10 min"),
            (2_040, "34 min"),
            (3_599, "59 min"),
            (3_900, "1 h 5 min"),
            (7_200, "2 h 0 min"),
        ] {
            let turn = only_turn(vec![prompt("Go.", 0), answer("Done.", seconds)]);
            assert_eq!(turn.activity, expected, "{seconds} s");
        }
    }

    #[test]
    fn the_duration_follows_a_last_in_between_answer_when_the_turn_ends_in_a_tool_call() {
        let turn = only_turn(vec![
            prompt("Go.", 0),
            answer("Looking.", 30),
            tool("Bash", "ls"),
        ]);

        assert_eq!(turn.activity, "Ran 1 command · 30 s");
    }

    #[test]
    fn the_duration_follows_the_tools_in_the_activity_line() {
        let turn = only_turn(vec![
            prompt("Go.", 0),
            tool("Read", "a.ts"),
            tool("Bash", "ls"),
            answer("Done.", 100),
        ]);

        assert_eq!(turn.activity, "Read 1 file · ran 1 command · 1 min 40 s");
    }

    #[test]
    fn no_duration_without_usable_times() {
        let untimed_prompt = TranscriptEntry::Prompt {
            text: "Go.".into(),
            time: String::new(),
        };
        let bad_prompt = TranscriptEntry::Prompt {
            text: "Go.".into(),
            time: "yesterday".into(),
        };
        let cases = [
            (
                "untimed answer",
                vec![prompt("Go.", 10), untimed_answer("Done.")],
            ),
            ("untimed prompt", vec![untimed_prompt, answer("Done.", 10)]),
            (
                "unparsable prompt time",
                vec![bad_prompt, answer("Done.", 10)],
            ),
            ("same time", vec![prompt("Go.", 10), answer("Done.", 10)]),
            (
                "answer before prompt",
                vec![prompt("Go.", 20), answer("Done.", 10)],
            ),
            ("no answer", vec![prompt("Go.", 0)]),
        ];

        for (case, entries) in cases {
            assert_eq!(activity_of(entries), "", "{case}");
        }
    }

    #[test]
    fn a_turn_serializes_with_a_kind_tag_and_camel_case_names() {
        let blocks = turns(vec![
            prompt("Fix it.", 0),
            tool("Read", "a.ts"),
            answer("Fixed.", 40),
            compaction("236k"),
        ]);

        assert_eq!(
            serde_json::to_value(&blocks).unwrap(),
            json!([
                {
                    "kind": "turn",
                    "prompt": "Fix it.",
                    "time": at(0),
                    "activity": "Read 1 file · 40 s",
                    "steps": [
                        { "kind": "tool", "name": "Read", "summary": "a.ts", "result": "" }
                    ],
                    "answer": "Fixed."
                },
                { "kind": "compaction", "amount": "236k" }
            ])
        );
    }
}
