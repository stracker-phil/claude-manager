//! One session log read in full, for reading it: the prompts, answers, tool calls with what came back, and
//! compactions, in order; and what the first request carried, by `/context` category.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::cost::{self, Category, ContentKind};

/// The reader keeps the latest entries of a very long session.
const MAX_ENTRIES: usize = 2_000;
/// Applied by `cut`.
const MAX_RESULT_CHARS: usize = 600;

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TranscriptEntry {
    Prompt {
        text: String,
        /// RFC 3339.
        time: String,
    },
    Answer {
        text: String,
        /// RFC 3339; empty when the log doesn't say.
        time: String,
    },
    Tool {
        /// `Read`, `Bash`.
        name: String,
        /// What it was asked: `tests/sync_test.ts`, `git log --oneline`.
        summary: String,
        /// What came back, cut short; empty until it came back.
        result: String,
    },
    /// The conversation was summarized to make room.
    Compaction {
        /// The context it held then: `236k`.
        amount: String,
    },
}

/// What the first request carried besides Claude Code's own share, by category, as estimated from its text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StartParts {
    pub tokens: Vec<(Category, u32)>,
}

impl StartParts {
    fn add(&mut self, category: Category, tokens: u32) {
        match self.tokens.iter_mut().find(|(known, _)| *known == category) {
            Some((_, sum)) => *sum = sum.saturating_add(tokens),
            None if tokens > 0 => self.tokens.push((category, tokens)),
            None => {}
        }
    }

    pub fn total(&self) -> u32 {
        self.tokens.iter().map(|(_, tokens)| tokens).sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Transcript {
    pub entries: Vec<TranscriptEntry>,
    pub left_out: usize,
    pub start: StartParts,
}

pub fn read<'a>(lines: impl IntoIterator<Item = &'a str>) -> Transcript {
    let mut reader = Reader::default();
    for line in lines {
        let Ok(entry) = serde_json::from_str::<Value>(line.trim()) else {
            continue;
        };
        if !flag(&entry, "isSidechain") {
            reader.entry(&entry);
        }
    }
    let mut transcript = reader.transcript;
    let total = transcript.entries.len();
    if total > MAX_ENTRIES {
        transcript.left_out = total - MAX_ENTRIES;
        transcript.entries.drain(..transcript.left_out);
    }
    transcript
}

#[derive(Default)]
struct Reader {
    transcript: Transcript,
    answered: bool,
    /// Where each tool call stands in `entries`, by its id, for the result that comes back later.
    call_slots: HashMap<String, usize>,
}

impl Reader {
    fn entry(&mut self, entry: &Value) {
        match entry.get("type").and_then(Value::as_str) {
            Some("attachment") if !self.answered => {
                if let Some(attachment) = entry.get("attachment") {
                    self.transcript.start.add_attachment(attachment);
                }
            }
            Some("system") if text(entry, "subtype") == Some("compact_boundary") => {
                let pre = entry
                    .pointer("/compactMetadata/preTokens")
                    .and_then(Value::as_u64);
                self.transcript.entries.push(TranscriptEntry::Compaction {
                    amount: pre.map_or_else(String::new, |pre| cost::compact(pre as u32)),
                });
            }
            Some("user") if !flag(entry, "isMeta") && !flag(entry, "isCompactSummary") => {
                self.user(entry)
            }
            Some("assistant") => {
                self.answered = true;
                self.assistant(entry);
            }
            _ => {}
        }
    }

    /// Typed prompts, and what came back from the tool calls.
    fn user(&mut self, entry: &Value) {
        let entries = &mut self.transcript.entries;
        match entry.pointer("/message/content") {
            Some(Value::String(prompt)) => push_prompt(entries, prompt, entry),
            Some(Value::Array(parts)) => {
                for part in parts {
                    match text(part, "type") {
                        Some("text") => {
                            push_prompt(entries, text(part, "text").unwrap_or_default(), entry)
                        }
                        Some("tool_result") => {
                            let id = text(part, "tool_use_id").unwrap_or_default();
                            if let Some(TranscriptEntry::Tool { result, .. }) = self
                                .call_slots
                                .get(id)
                                .and_then(|index| entries.get_mut(*index))
                            {
                                *result =
                                    cut(&leaf_text(part.get("content").unwrap_or(&Value::Null)));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Answers and tool calls.
    fn assistant(&mut self, entry: &Value) {
        let Some(Value::Array(parts)) = entry.pointer("/message/content") else {
            return;
        };
        let entries = &mut self.transcript.entries;
        let time = text(entry, "timestamp").unwrap_or_default();
        for part in parts {
            match text(part, "type") {
                Some("text") => {
                    let answer = text(part, "text").unwrap_or_default().trim();
                    if !answer.is_empty() {
                        entries.push(TranscriptEntry::Answer {
                            text: answer.into(),
                            time: time.into(),
                        });
                    }
                }
                Some("tool_use") => {
                    if let Some(id) = text(part, "id") {
                        self.call_slots.insert(id.to_string(), entries.len());
                    }
                    entries.push(TranscriptEntry::Tool {
                        name: text(part, "name").unwrap_or_default().to_string(),
                        summary: tool_summary(part.get("input").unwrap_or(&Value::Null)),
                        result: String::new(),
                    });
                }
                _ => {}
            }
        }
    }
}

fn flag(entry: &Value, key: &str) -> bool {
    entry.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

/// A typed prompt; a slash command as `/name args`, Claude Code's own notes left out.
fn push_prompt(entries: &mut Vec<TranscriptEntry>, prompt: &str, entry: &Value) {
    let shown = match between(prompt, "<command-name>", "</command-name>") {
        Some(name) => {
            let args = between(prompt, "<command-args>", "</command-args>").unwrap_or_default();
            format!("{name} {args}").trim().to_string()
        }
        None if prompt.trim_start().starts_with('<') => return,
        None => prompt.trim().to_string(),
    };
    if shown.is_empty() {
        return;
    }
    entries.push(TranscriptEntry::Prompt {
        text: shown,
        time: text(entry, "timestamp").unwrap_or_default().into(),
    });
}

fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = text.find(open)? + open.len();
    let end = text[start..].find(close)? + start;
    Some(text[start..end].trim())
}

/// What a tool was asked, in a few words.
fn tool_summary(input: &Value) -> String {
    const KEYS: [&str; 9] = [
        "file_path",
        "command",
        "pattern",
        "path",
        "url",
        "query",
        "skill",
        "description",
        "prompt",
    ];
    KEYS.iter()
        .find_map(|key| text(input, key))
        .or_else(|| input.as_object()?.values().find_map(Value::as_str))
        .map(|summary| {
            summary
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(160)
                .collect()
        })
        .unwrap_or_default()
}

fn cut(text: &str) -> String {
    let text = text.trim();
    if text.chars().count() <= MAX_RESULT_CHARS {
        return text.into();
    }
    let kept: String = text.chars().take(MAX_RESULT_CHARS).collect();
    format!("{kept}…")
}

/// Every string in `value`, one per line, without the metadata keys `type`, `tool_use_id` and `path`, which are
/// no result text.
fn leaf_text(value: &Value) -> String {
    let mut found = Vec::new();
    collect_strings(value, &mut found);
    found.join("\n")
}

fn collect_strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
    match value {
        Value::String(text) => found.push(text),
        Value::Array(items) => items.iter().for_each(|item| collect_strings(item, found)),
        Value::Object(map) => map
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "type" | "tool_use_id" | "path"))
            .for_each(|(_, item)| collect_strings(item, found)),
        _ => {}
    }
}

impl StartParts {
    /// What one attachment of the first request adds to its category; Claude Code's own notes stay in the core.
    pub fn add_attachment(&mut self, attachment: &Value) {
        let prose = |value: Option<&Value>| {
            cost::estimate(
                &value.map(leaf_text).unwrap_or_default(),
                ContentKind::Prose,
            )
        };
        match text(attachment, "type") {
            Some("instructions") => {
                for file in attachment
                    .get("files")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let category = if text(file, "type") == Some("AutoMem") {
                        Category::Memory
                    } else {
                        Category::ContextFiles
                    };
                    self.add(category, prose(file.get("content")));
                }
            }
            Some("skill_listing") => self.add(Category::Skills, prose(attachment.get("content"))),
            Some("agent_listing_delta") => {
                self.add(Category::Agents, prose(attachment.get("addedLines")))
            }
            Some("mcp_instructions_delta") => {
                self.add(Category::Mcp, prose(attachment.get("addedBlocks")))
            }
            Some("deferred_tools_delta") => {
                let names: Vec<&str> = attachment
                    .get("addedNames")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|name| name.starts_with("mcp__"))
                    .collect();
                self.add(
                    Category::Mcp,
                    cost::estimate(&names.join("\n"), ContentKind::Structured),
                );
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(minute: u32) -> String {
        format!("2026-11-10T09:{minute:02}:00Z")
    }

    fn user(minute: u32, content: Value) -> String {
        json!({ "type": "user", "timestamp": at(minute), "message": { "role": "user", "content": content } })
            .to_string()
    }

    fn prompt(minute: u32, text: &str) -> String {
        user(minute, json!(text))
    }

    fn assistant(parts: Value) -> String {
        json!({
            "type": "assistant",
            "message": { "role": "assistant", "model": "claude-opus-5-5", "content": parts }
        })
        .to_string()
    }

    fn says(text: &str) -> String {
        assistant(json!([{ "type": "text", "text": text }]))
    }

    fn says_at(minute: u32, text: &str) -> String {
        let mut value: Value = serde_json::from_str(&says(text)).unwrap();
        value["timestamp"] = json!(at(minute));
        value.to_string()
    }

    fn calls(id: &str, name: &str, input: Value) -> String {
        assistant(json!([{ "type": "tool_use", "id": id, "name": name, "input": input }]))
    }

    fn returns(id: &str, content: Value) -> String {
        user(
            0,
            json!([{ "type": "tool_result", "tool_use_id": id, "content": content }]),
        )
    }

    fn attachment(attachment: Value) -> String {
        json!({ "type": "attachment", "attachment": attachment }).to_string()
    }

    fn compaction(pre_tokens: Option<u32>) -> String {
        json!({
            "type": "system", "subtype": "compact_boundary",
            "compactMetadata": { "trigger": "auto", "preTokens": pre_tokens }
        })
        .to_string()
    }

    fn transcript(lines: &[String]) -> Transcript {
        read(lines.iter().map(String::as_str))
    }

    fn entries(lines: &[String]) -> Vec<TranscriptEntry> {
        transcript(lines).entries
    }

    fn prose(text: &str) -> u32 {
        cost::estimate(text, ContentKind::Prose)
    }

    #[test]
    fn an_empty_log_has_no_entries_and_no_start() {
        assert_eq!(read([]), Transcript::default());
    }

    #[test]
    fn prompts_answers_and_tool_calls_come_in_the_order_they_were_written() {
        let found = entries(&[
            prompt(1, "Find out why the sync test is flaky."),
            calls(
                "toolu_1",
                "Grep",
                json!({ "pattern": "setTimeout", "path": "src/sync" }),
            ),
            returns(
                "toolu_1",
                json!("src/sync/queue.ts:42: setTimeout(flush, 50)"),
            ),
            says("  The test waits a fixed 50 ms.\n"),
        ]);

        assert_eq!(
            found,
            vec![
                TranscriptEntry::Prompt {
                    text: "Find out why the sync test is flaky.".into(),
                    time: at(1)
                },
                TranscriptEntry::Tool {
                    name: "Grep".into(),
                    summary: "setTimeout".into(),
                    result: "src/sync/queue.ts:42: setTimeout(flush, 50)".into()
                },
                TranscriptEntry::Answer {
                    text: "The test waits a fixed 50 ms.".into(),
                    time: String::new()
                },
            ]
        );
    }

    #[test]
    fn an_answer_carries_the_timestamp_of_its_log_entry() {
        let found = entries(&[says_at(7, "Done."), says("No time.")]);

        assert_eq!(
            found,
            vec![
                TranscriptEntry::Answer {
                    text: "Done.".into(),
                    time: at(7)
                },
                TranscriptEntry::Answer {
                    text: "No time.".into(),
                    time: String::new()
                },
            ]
        );
    }

    #[test]
    fn entries_serialize_with_a_kind_tag_for_the_page() {
        let found = entries(&[
            prompt(1, "Hi"),
            says("Hello."),
            calls("toolu_1", "Read", json!({ "file_path": "README.md" })),
            compaction(Some(236_000)),
        ]);

        assert_eq!(
            serde_json::to_value(&found).unwrap(),
            json!([
                { "kind": "prompt", "text": "Hi", "time": at(1) },
                { "kind": "answer", "text": "Hello.", "time": "" },
                { "kind": "tool", "name": "Read", "summary": "README.md", "result": "" },
                { "kind": "compaction", "amount": "236k" },
            ])
        );
    }

    #[test]
    fn a_slash_command_reads_as_its_name_and_arguments() {
        let command = |args: &str| {
            prompt(
                1,
                &format!(
                    "<command-message>release</command-message>\n<command-name>/release</command-name>\n<command-args>{args}</command-args>"
                ),
            )
        };

        let found = entries(&[command("2.4 --dry-run"), command("")]);

        assert_eq!(
            found,
            vec![
                TranscriptEntry::Prompt {
                    text: "/release 2.4 --dry-run".into(),
                    time: at(1)
                },
                TranscriptEntry::Prompt {
                    text: "/release".into(),
                    time: at(1)
                },
            ]
        );
    }

    #[test]
    fn claude_codes_own_notes_in_the_prompts_are_left_out() {
        let found = entries(&[
            prompt(1, "<local-command-stdout>Compacted</local-command-stdout>"),
            prompt(2, "  <system-reminder>Today is Tuesday.</system-reminder>"),
            prompt(3, "   "),
            prompt(4, "  Commit it.  "),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Prompt {
                text: "Commit it.".into(),
                time: at(4)
            }]
        );
    }

    #[test]
    fn a_prompt_of_text_parts_gives_one_entry_per_part_and_skips_other_parts() {
        let found = entries(&[user(
            1,
            json!([
                { "type": "text", "text": "Rename the command." },
                { "type": "image", "source": {} },
                { "type": "text", "text": "Keep the shortcut." }
            ]),
        )]);

        assert_eq!(
            found,
            vec![
                TranscriptEntry::Prompt {
                    text: "Rename the command.".into(),
                    time: at(1)
                },
                TranscriptEntry::Prompt {
                    text: "Keep the shortcut.".into(),
                    time: at(1)
                },
            ]
        );
    }

    #[test]
    fn meta_entries_compact_summaries_and_sidechains_are_left_out() {
        let flagged = |flag: &str, line: String| {
            let mut value: Value = serde_json::from_str(&line).unwrap();
            value[flag] = json!(true);
            value.to_string()
        };

        let found = entries(&[
            flagged("isMeta", prompt(1, "Caveat: generated by the user.")),
            flagged(
                "isCompactSummary",
                prompt(2, "Summary of the conversation so far."),
            ),
            flagged("isSidechain", prompt(3, "Search the repository.")),
            flagged("isSidechain", says("Found three files.")),
            flagged(
                "isSidechain",
                calls("toolu_9", "Grep", json!({ "pattern": "TODO" })),
            ),
            prompt(4, "Go on."),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Prompt {
                text: "Go on.".into(),
                time: at(4)
            }]
        );
    }

    #[test]
    fn answers_keep_only_their_text_and_drop_blank_ones() {
        let found = entries(&[
            assistant(json!([
                { "type": "thinking", "thinking": "Let me check." },
                { "type": "text", "text": "   " },
                { "type": "text", "text": "Done." }
            ])),
            json!({ "type": "assistant", "message": { "content": "plain" } }).to_string(),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Answer {
                text: "Done.".into(),
                time: String::new()
            }]
        );
    }

    #[test]
    fn a_tool_is_summarized_by_the_first_of_its_known_inputs() {
        let summary = |input: Value| match entries(&[calls("toolu_1", "Tool", input)]).remove(0) {
            TranscriptEntry::Tool { summary, .. } => summary,
            other => panic!("{other:?}"),
        };

        for (input, expected) in [
            (
                json!({ "command": "ls", "file_path": "src/main.ts" }),
                "src/main.ts",
            ),
            (
                json!({ "command": "git log --oneline v2.3..HEAD", "description": "List changes" }),
                "git log --oneline v2.3..HEAD",
            ),
            (
                json!({ "pattern": "setTimeout", "path": "src" }),
                "setTimeout",
            ),
            (
                json!({ "url": "https://example.com/docs" }),
                "https://example.com/docs",
            ),
            (json!({ "query": "sync queue" }), "sync queue"),
            (json!({ "skill": "release-notes" }), "release-notes"),
            (json!({ "prompt": "Review the diff" }), "Review the diff"),
            (
                json!({ "count": 3, "label": "first string" }),
                "first string",
            ),
            (json!({ "command": "echo one\necho two" }), "echo one"),
            (json!({ "count": 3 }), ""),
            (Value::Null, ""),
        ] {
            assert_eq!(summary(input.clone()), expected, "{input}");
        }
    }

    #[test]
    fn a_tool_summary_is_cut_at_160_characters() {
        let long = "ü".repeat(200);

        let found = entries(&[calls("toolu_1", "Bash", json!({ "command": long }))]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Tool {
                name: "Bash".into(),
                summary: "ü".repeat(160),
                result: String::new()
            }]
        );
    }

    #[test]
    fn a_result_joins_every_text_that_came_back() {
        let found = entries(&[
            calls("toolu_1", "Read", json!({ "file_path": "a.ts" })),
            returns(
                "toolu_1",
                json!([{ "type": "text", "text": "line one" }, { "type": "text", "text": "line two" }]),
            ),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Tool {
                name: "Read".into(),
                summary: "a.ts".into(),
                result: "line one\nline two".into()
            }]
        );
    }

    #[test]
    fn a_long_result_is_cut_at_600_characters_with_an_ellipsis() {
        let body = "x".repeat(601);
        let exact = "y".repeat(600);

        let found = entries(&[
            calls("toolu_1", "Bash", json!({ "command": "cat big.log" })),
            returns("toolu_1", json!(body)),
            calls("toolu_2", "Bash", json!({ "command": "cat exact.log" })),
            returns("toolu_2", json!(exact)),
        ]);

        let results: Vec<&str> = found
            .iter()
            .map(|entry| match entry {
                TranscriptEntry::Tool { result, .. } => result.as_str(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(results, [format!("{}…", "x".repeat(600)), exact]);
    }

    #[test]
    fn a_result_for_no_known_call_is_ignored_and_a_call_still_waiting_has_an_empty_result() {
        let found = entries(&[
            returns("toolu_gone", json!("stray")),
            calls("toolu_1", "Bash", json!({ "command": "sleep 60" })),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Tool {
                name: "Bash".into(),
                summary: "sleep 60".into(),
                result: String::new()
            }]
        );
    }

    #[test]
    fn a_compaction_shows_the_context_it_held_or_nothing_when_unknown() {
        let found = entries(&[compaction(Some(236_000)), compaction(None)]);

        assert_eq!(
            found,
            vec![
                TranscriptEntry::Compaction {
                    amount: "236k".into()
                },
                TranscriptEntry::Compaction {
                    amount: String::new()
                },
            ]
        );
    }

    #[test]
    fn a_very_long_session_keeps_its_latest_2000_entries_and_counts_the_rest() {
        let lines: Vec<String> = (0..2_005)
            .map(|number| prompt(1, &format!("Prompt {number}")))
            .collect();

        let read = transcript(&lines);

        assert_eq!(read.entries.len(), 2_000);
        assert_eq!(read.left_out, 5);
        assert_eq!(
            read.entries.first(),
            Some(&TranscriptEntry::Prompt {
                text: "Prompt 5".into(),
                time: at(1)
            })
        );
        assert_eq!(
            read.entries.last(),
            Some(&TranscriptEntry::Prompt {
                text: "Prompt 2004".into(),
                time: at(1)
            })
        );
    }

    #[test]
    fn a_session_of_exactly_2000_entries_leaves_none_out() {
        let lines: Vec<String> = (0..2_000)
            .map(|number| prompt(1, &format!("Prompt {number}")))
            .collect();

        let read = transcript(&lines);

        assert_eq!(read.entries.len(), 2_000);
        assert_eq!(read.left_out, 0);
    }

    #[test]
    fn lines_that_are_no_entries_are_skipped() {
        let found = entries(&[
            "not json".into(),
            String::new(),
            "[1]".into(),
            r#"{"type":"user""#.into(),
            prompt(1, "Hi"),
        ]);

        assert_eq!(
            found,
            vec![TranscriptEntry::Prompt {
                text: "Hi".into(),
                time: at(1)
            }]
        );
    }

    #[test]
    fn the_start_counts_each_attachment_in_its_category() {
        let instructions = "Answer briefly. Prefer plain words.";
        let project = "Project notes for the assistant.";
        let memory = "- Run the sync test against the staging database.";
        let skills =
            "- release-notes: Drafts release notes from merged changes\n- standup: Daily summary";
        let agents = ["- reviewer: Reviews a diff", "- planner: Plans a change"];
        let blocks = ["notes-index: search the notes", "docs: browse the docs"];

        let start = transcript(&[
            prompt(1, "Hi"),
            attachment(json!({ "type": "instructions", "files": [
                { "type": "User", "path": "~/.claude/CLAUDE.md", "content": instructions },
                { "type": "Project", "path": "CLAUDE.md", "content": project },
                { "type": "AutoMem", "path": "MEMORY.md", "content": memory },
            ] })),
            attachment(json!({ "type": "skill_listing", "content": skills })),
            attachment(json!({ "type": "agent_listing_delta", "addedLines": agents })),
            attachment(json!({ "type": "mcp_instructions_delta", "addedBlocks": blocks })),
            says("Hello."),
        ])
        .start;

        assert_eq!(
            start.tokens,
            vec![
                (Category::ContextFiles, prose(instructions) + prose(project)),
                (Category::Memory, prose(memory)),
                (Category::Skills, prose(skills)),
                (Category::Agents, prose(&agents.join("\n"))),
                (Category::Mcp, prose(&blocks.join("\n"))),
            ]
        );
        assert_eq!(
            start.total(),
            prose(instructions)
                + prose(project)
                + prose(memory)
                + prose(skills)
                + prose(&agents.join("\n"))
                + prose(&blocks.join("\n"))
        );
    }

    #[test]
    fn deferred_mcp_tools_count_by_name_as_structured_text() {
        let start = transcript(&[
            prompt(1, "Hi"),
            attachment(json!({ "type": "deferred_tools_delta", "addedNames": [
                "mcp__notes-index__search", "WebFetch", "mcp__notes-index__open"
            ] })),
            says("Hello."),
        ])
        .start;

        assert_eq!(
            start.tokens,
            vec![(
                Category::Mcp,
                cost::estimate(
                    "mcp__notes-index__search\nmcp__notes-index__open",
                    ContentKind::Structured
                )
            )]
        );
    }

    #[test]
    fn a_deferred_tools_attachment_without_mcp_tools_adds_nothing() {
        let start = transcript(&[
            attachment(
                json!({ "type": "deferred_tools_delta", "addedNames": ["WebFetch", "TodoWrite"] }),
            ),
            says("Hello."),
        ])
        .start;

        assert_eq!(start, StartParts::default());
    }

    #[test]
    fn attachments_after_the_first_answer_and_other_kinds_are_not_part_of_the_start() {
        let start = transcript(&[
            prompt(1, "Hi"),
            attachment(json!({ "type": "environment", "snapshot": { "platform": "darwin" } })),
            attachment(json!({ "type": "date", "date": "today" })),
            attachment(json!({ "type": "skill_listing", "content": "" })),
            says("Hello."),
            attachment(
                json!({ "type": "skill_listing", "content": "- late: arrives after the answer" }),
            ),
        ])
        .start;

        assert_eq!(start, StartParts::default());
    }

    #[test]
    fn a_tool_call_ends_the_start_like_an_answer_does() {
        let start = transcript(&[
            prompt(1, "Hi"),
            calls("toolu_1", "Read", json!({ "file_path": "a.ts" })),
            attachment(
                json!({ "type": "skill_listing", "content": "- late: arrives after the call" }),
            ),
        ])
        .start;

        assert_eq!(start, StartParts::default());
    }
}
