//! The demo world's session logs, in the shape Claude Code writes them: one JSON entry per line, the context
//! Claude Code adds as attachments before the first answer, answers with their token usage, tool calls and their
//! results, a compaction and the title Claude Code gives a session.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Utc};
use serde_json::{Value, json};

/// Seconds since the epoch the logs' timestamps count back from, fixed like the demo's other dates so that
/// seeding twice writes the same files.
const LOGGED_AT_SECS: u64 = 1_793_100_000;

/// The moment the demo logs' timestamps count back from.
pub fn logged_at() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(LOGGED_AT_SECS)
}

/// One tool call of a turn: the tool, its input and what came back.
pub struct DemoTool {
    pub name: &'static str,
    pub input: &'static str,
    pub result: &'static str,
}

pub struct DemoTurn {
    pub prompt: &'static str,
    pub tools: &'static [DemoTool],
    pub answer: &'static str,
    /// The context the turn's answer carried.
    pub context: u32,
}

pub struct DemoSession {
    pub id: &'static str,
    pub title: &'static str,
    pub branch: &'static str,
    pub model: &'static str,
    /// How long ago it started.
    pub days_ago: u64,
    /// The context the first request carried, below the warning threshold.
    pub start: u32,
    /// Compacted after this turn, with the context it held then.
    pub compacted: Option<(usize, u32)>,
    pub turns: &'static [DemoTurn],
}

const MINUTE: Duration = Duration::from_secs(60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// What the first request carried besides the prompt, as Claude Code lists it before the first answer.
fn attachments(cwd: &str) -> Vec<Value> {
    vec![
        json!({ "type": "environment", "snapshot": { "workingDirectory": cwd, "isGitRepo": true, "platform": "darwin" } }),
        json!({ "type": "agent_listing_delta", "addedTypes": ["Explore", "Plan", "reviewer"], "isInitial": true }),
        json!({ "type": "skill_listing", "names": ["release-notes", "standup"], "skillCount": 2, "isInitial": true,
                "content": "- release-notes: Drafts release notes from merged changes\n- standup: Daily summary" }),
        json!({ "type": "instructions", "files": [
            { "type": "User", "path": "~/.claude/CLAUDE.md", "content": "Answer briefly. Prefer plain words." },
            { "type": "Project", "path": "CLAUDE.md", "content": "Project notes for the assistant." }
        ] }),
        json!({ "type": "date", "date": "today" }),
    ]
}

/// The log of `session`, run in `cwd`, as of `now`.
pub fn session_log(session: &DemoSession, cwd: &str, now: SystemTime) -> String {
    let start = now
        .checked_sub(DAY * session.days_ago as u32)
        .unwrap_or(now);
    let mut clock = start;
    let mut lines: Vec<Value> = Vec::new();
    let mut entry = |kind: &str, fields: Value, clock: &mut SystemTime| {
        *clock += MINUTE;
        let mut value = json!({
            "type": kind,
            "sessionId": session.id,
            "cwd": cwd,
            "gitBranch": session.branch,
            "timestamp": DateTime::<Utc>::from(*clock).to_rfc3339(),
        });
        if let (Some(map), Value::Object(extra)) = (value.as_object_mut(), fields) {
            map.extend(extra);
        }
        lines.push(value);
    };
    let mut first = true;
    let mut last = session.start;
    for (index, turn) in session.turns.iter().enumerate() {
        entry(
            "user",
            json!({ "message": { "role": "user", "content": turn.prompt } }),
            &mut clock,
        );
        if index == 0 {
            for attachment in attachments(cwd) {
                entry(
                    "attachment",
                    json!({ "attachment": attachment }),
                    &mut clock,
                );
            }
        }
        for (call, tool) in turn.tools.iter().enumerate() {
            let id = format!("toolu_demo_{index}_{call}");
            let carried = ramp(
                first,
                session.start,
                last,
                turn.context,
                call as u32 + 1,
                turn.tools.len() as u32 + 1,
            );
            (first, last) = (false, carried);
            entry(
                "assistant",
                json!({ "message": {
                    "role": "assistant", "model": session.model,
                    "content": [{ "type": "tool_use", "id": id, "name": tool.name, "input": serde_json::from_str::<Value>(tool.input).unwrap_or(Value::Null) }],
                    "usage": usage(carried),
                } }),
                &mut clock,
            );
            entry(
                "user",
                json!({ "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": tool.result }] } }),
                &mut clock,
            );
        }
        let carried = ramp(first, session.start, last, turn.context, 1, 1);
        (first, last) = (false, carried);
        entry(
            "assistant",
            json!({ "message": {
                "role": "assistant", "model": session.model,
                "content": [{ "type": "text", "text": turn.answer }],
                "usage": usage(carried),
            } }),
            &mut clock,
        );
        if index == 0 {
            entry("ai-title", json!({ "aiTitle": session.title }), &mut clock);
        }
        if let Some((after, pre_tokens)) = session.compacted
            && after == index
        {
            entry(
                "system",
                json!({ "subtype": "compact_boundary", "compactMetadata": { "trigger": "auto", "preTokens": pre_tokens } }),
                &mut clock,
            );
            entry(
                "user",
                json!({ "isCompactSummary": true, "message": { "role": "user", "content": "Summary of the conversation so far." } }),
                &mut clock,
            );
        }
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// When the session's last entry was written: its start plus a minute per entry.
pub fn session_end(log: &str, session: &DemoSession, now: SystemTime) -> SystemTime {
    let start = now
        .checked_sub(DAY * session.days_ago as u32)
        .unwrap_or(now);
    start + MINUTE * log.lines().count() as u32
}

/// The context of an assistant entry: the session's `start` for its first one, then climbing from `last` towards
/// `target` in `steps` equal steps (`step` of them done), or straight to `target` when that is below `last`.
fn ramp(first: bool, start: u32, last: u32, target: u32, step: u32, steps: u32) -> u32 {
    if first {
        start
    } else if target >= last {
        last + (target - last) * step / steps
    } else {
        target
    }
}

fn usage(context: u32) -> Value {
    json!({ "input_tokens": 3, "cache_creation_input_tokens": context / 4, "cache_read_input_tokens": context - 3 - context / 4, "output_tokens": 220 })
}

/// Northwind Notes' sessions on the default profile, newest first.
pub const NORTHWIND_SESSIONS: &[DemoSession] = &[
    DemoSession {
        id: "6f1d2c3b-0a4e-4f5a-9b8c-1d2e3f4a5b6c",
        title: "Draft the 2.4 release notes",
        branch: "main",
        model: "claude-opus-5-5",
        days_ago: 1,
        start: 27_000,
        compacted: None,
        turns: &[
            DemoTurn {
                prompt: "Draft the release notes for 2.4 from the merged changes.",
                tools: &[DemoTool {
                    name: "Bash",
                    input: r#"{"command":"git log --oneline v2.3..HEAD","description":"List changes since 2.3"}"#,
                    result: "a1b2c3d Add tag filters\nd4e5f6a Fix sync on wake\n0f9e8d7 Faster search",
                }],
                answer: "Here is a draft:\n\n## 2.4\n\n- Filter notes by tag\n- Search is faster\n- Sync resumes after sleep",
                context: 27_400,
            },
            DemoTurn {
                prompt: "Make the sync line clearer.",
                tools: &[],
                answer: "- Notes sync again as soon as your Mac wakes up",
                context: 28_100,
            },
        ],
    },
    DemoSession {
        id: "2a3b4c5d-6e7f-4a8b-9c0d-e1f2a3b4c5d6",
        title: "Fix the flaky sync test",
        branch: "fix/sync-test",
        model: "claude-opus-5-5",
        days_ago: 4,
        start: 26_800,
        compacted: Some((1, 236_000)),
        turns: &[
            DemoTurn {
                prompt: "The sync test fails every few runs. Find out why.",
                tools: &[
                    DemoTool {
                        name: "Read",
                        input: r#"{"file_path":"tests/sync_test.ts"}"#,
                        result: "it('syncs after wake', async () => { ... })",
                    },
                    DemoTool {
                        name: "Grep",
                        input: r#"{"pattern":"setTimeout","path":"src/sync"}"#,
                        result: "src/sync/queue.ts:42: setTimeout(flush, 50)",
                    },
                ],
                answer: "The test waits a fixed 50 ms while the queue flushes on a timer; under load the flush comes later.",
                context: 120_500,
            },
            DemoTurn {
                prompt: "Make the test wait for the flush instead.",
                tools: &[DemoTool {
                    name: "Edit",
                    input: r#"{"file_path":"tests/sync_test.ts","old_string":"await sleep(50)","new_string":"await queue.flushed()"}"#,
                    result: "The file was updated.",
                }],
                answer: "The test now waits for the queue's flushed promise. 200 runs passed.",
                context: 236_000,
            },
            DemoTurn {
                prompt: "Commit it.",
                tools: &[],
                answer: "Committed as \"Wait for the sync queue in the wake test\".",
                context: 24_800,
            },
        ],
    },
    DemoSession {
        id: "9e8d7c6b-5a4f-4e3d-8c2b-1a0f9e8d7c6b",
        title: "Rename the export command",
        branch: "main",
        model: "claude-sonnet-5-5",
        days_ago: 9,
        start: 28_900,
        compacted: None,
        turns: &[DemoTurn {
            prompt: "Rename the export command to Share.",
            tools: &[],
            answer: "Renamed it in the menu, the palette and the docs.",
            context: 28_900,
        }],
    },
];

/// acme-api's sessions on the default profile.
pub const ACME_SESSIONS: &[DemoSession] = &[DemoSession {
    id: "4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f",
    title: "Add rate limits to the API",
    branch: "feature/rate-limits",
    model: "claude-sonnet-5-5",
    days_ago: 2,
    start: 26_300,
    compacted: None,
    turns: &[DemoTurn {
        prompt: "Add a rate limit of 100 requests a minute per key.",
        tools: &[],
        answer: "Added a token bucket per API key in the middleware, with a 429 and Retry-After when it runs out.",
        context: 26_300,
    }],
}];
