//! One session log, summarized in a single pass: what the session ran on, what its first request carried and how
//! full its context got. Claude Code writes one JSON entry per line in an internal format; whatever this reader
//! doesn't recognize is skipped, never an error.

use serde::Deserialize;
use serde_json::Value;

use super::transcript::StartParts;
use crate::cost::{self, ContentKind};

/// What a log says about its session; every field is `None` or 0 when the log doesn't tell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionLog {
    /// The title Claude Code gave the session.
    pub title: Option<String>,
    /// The first prompt typed.
    pub first_prompt: Option<String>,
    /// RFC 3339 timestamps of the first and the last entry.
    pub started: Option<String>,
    pub ended: Option<String>,
    /// The model of the first answer: `claude-opus-5-5`.
    pub model: Option<String>,
    pub branch: Option<String>,
    /// The context the first request carried, the first prompt included; `None` for a session that continues an
    /// earlier one (resumed or compacted before its first answer).
    pub start_tokens: Option<u32>,
    /// The estimated tokens of the first prompt, part of `start_tokens`.
    pub prompt_tokens: u32,
    /// What the first request's instructions files, listings and MCP tool names carried, estimated from their
    /// text (`transcript::StartParts`); the rest of `start_tokens` is Claude Code's own share.
    pub listed_tokens: u32,
    /// The fullest context any request carried, compacted requests included.
    pub peak_tokens: u32,
    pub compactions: u32,
    /// Prompts typed and answers given.
    pub prompts: u32,
    pub answers: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(rename = "type")]
    kind: Option<String>,
    subtype: Option<String>,
    timestamp: Option<String>,
    git_branch: Option<String>,
    #[serde(default)]
    is_meta: bool,
    #[serde(default)]
    is_sidechain: bool,
    #[serde(default)]
    is_compact_summary: bool,
    compact_metadata: Option<CompactMetadata>,
    ai_title: Option<String>,
    message: Option<Message>,
    attachment: Option<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompactMetadata {
    pre_tokens: Option<u32>,
}

#[derive(Deserialize)]
struct Message {
    model: Option<String>,
    usage: Option<Usage>,
    content: Option<Value>,
}

#[derive(Deserialize)]
struct Usage {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    cache_creation_input_tokens: u32,
    #[serde(default)]
    cache_read_input_tokens: u32,
}

impl Usage {
    fn context(&self) -> u32 {
        self.input_tokens
            .saturating_add(self.cache_creation_input_tokens)
            .saturating_add(self.cache_read_input_tokens)
    }
}

/// Claude Code's stand-in model for answers it made up itself (errors, interruptions).
const SYNTHETIC_MODEL: &str = "<synthetic>";

pub fn summarize<'a>(lines: impl IntoIterator<Item = &'a str>) -> SessionLog {
    let mut log = SessionLog::default();
    let mut continues_earlier = false;
    let mut listed = StartParts::default();
    for line in lines {
        let Ok(entry) = serde_json::from_str::<Entry>(line.trim()) else {
            continue;
        };
        if entry.is_sidechain {
            continue;
        }
        if let Some(timestamp) = &entry.timestamp {
            log.started.get_or_insert_with(|| timestamp.clone());
            log.ended = Some(timestamp.clone());
        }
        if log.branch.is_none() {
            log.branch = entry.git_branch.filter(|branch| !branch.is_empty());
        }
        let answered = log.model.is_some();
        match entry.kind.as_deref() {
            Some("ai-title") => log.title = entry.ai_title.or(log.title.take()),
            Some("attachment") if !answered => {
                if let Some(attachment) = &entry.attachment {
                    listed.add_attachment(attachment);
                }
            }
            Some("system") if entry.subtype.as_deref() == Some("compact_boundary") => {
                log.compactions += 1;
                continues_earlier |= !answered;
                if let Some(pre) = entry.compact_metadata.and_then(|meta| meta.pre_tokens) {
                    log.peak_tokens = log.peak_tokens.max(pre);
                }
            }
            Some("user") => {
                continues_earlier |= entry.is_compact_summary && !answered;
                if entry.is_meta || entry.is_compact_summary {
                    continue;
                }
                let Some(text) = entry.message.and_then(|m| m.content).and_then(prompt_text) else {
                    continue;
                };
                log.prompts += 1;
                if log.first_prompt.is_none() {
                    log.prompt_tokens = cost::estimate(&text, ContentKind::Prose);
                    log.first_prompt = Some(text);
                }
            }
            Some("assistant") => {
                let Some(message) = entry.message else {
                    continue;
                };
                let model = message.model.filter(|model| model != SYNTHETIC_MODEL);
                let (Some(model), Some(usage)) = (model, message.usage) else {
                    continue;
                };
                let context = usage.context();
                log.peak_tokens = log.peak_tokens.max(context);
                if !answered {
                    log.model = Some(model);
                    let starts_on_first_prompt = !continues_earlier && log.first_prompt.is_some();
                    log.start_tokens = starts_on_first_prompt.then_some(context);
                }
                log.answers += 1;
            }
            _ => {}
        }
    }
    log.listed_tokens = listed.total();
    log
}

/// The text of a typed prompt; `None` for tool results, which come back as user entries too.
fn prompt_text(content: Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text),
        Value::Array(parts) => {
            let texts: Vec<String> = parts
                .into_iter()
                .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|part| part.get("text").and_then(Value::as_str).map(str::to_string))
                .collect();
            (!texts.is_empty()).then(|| texts.join("\n"))
        }
        _ => None,
    }
    .filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(minute: u32) -> String {
        format!("2026-11-10T09:{minute:02}:00Z")
    }

    fn user(minute: u32, text: &str) -> String {
        json!({
            "type": "user", "timestamp": at(minute), "gitBranch": "main",
            "message": { "role": "user", "content": text }
        })
        .to_string()
    }

    fn answer(minute: u32, model: &str, input: u32, created: u32, read: u32) -> String {
        json!({
            "type": "assistant", "timestamp": at(minute),
            "message": {
                "role": "assistant", "model": model,
                "content": [{ "type": "text", "text": "Done." }],
                "usage": {
                    "input_tokens": input,
                    "cache_creation_input_tokens": created,
                    "cache_read_input_tokens": read,
                    "output_tokens": 50
                }
            }
        })
        .to_string()
    }

    fn compaction(minute: u32, pre_tokens: u32) -> String {
        json!({
            "type": "system", "subtype": "compact_boundary", "timestamp": at(minute),
            "compactMetadata": { "trigger": "auto", "preTokens": pre_tokens }
        })
        .to_string()
    }

    fn compact_summary(minute: u32) -> String {
        json!({
            "type": "user", "isCompactSummary": true, "timestamp": at(minute),
            "message": { "role": "user", "content": "Summary of the conversation so far." }
        })
        .to_string()
    }

    fn summary(lines: &[String]) -> SessionLog {
        summarize(lines.iter().map(String::as_str))
    }

    const OPUS: &str = "claude-opus-5-5";

    fn attachment(attachment: Value) -> String {
        json!({ "type": "attachment", "timestamp": at(0), "attachment": attachment }).to_string()
    }

    fn sidechain(entry: String) -> String {
        let mut value: Value = serde_json::from_str(&entry).unwrap();
        value["isSidechain"] = json!(true);
        value.to_string()
    }

    #[test]
    fn what_the_first_request_lists_is_counted_from_the_attachments_before_the_first_answer() {
        let instructions = "Answer briefly. Prefer plain words.";
        let skills = "- release-notes: Drafts release notes from merged changes";
        let agents = "- reviewer: Reviews a diff";
        let log = summary(&[
            user(0, "Hi"),
            attachment(json!({ "type": "instructions", "files": [
                { "type": "User", "path": "~/.claude/CLAUDE.md", "content": instructions }
            ] })),
            attachment(json!({ "type": "skill_listing", "content": skills })),
            attachment(json!({ "type": "agent_listing_delta", "addedLines": [agents] })),
            attachment(json!({ "type": "environment", "snapshot": { "platform": "darwin" } })),
            answer(1, OPUS, 3, 0, 20_000),
        ]);

        assert_eq!(
            log.listed_tokens,
            cost::estimate(instructions, ContentKind::Prose)
                + cost::estimate(skills, ContentKind::Prose)
                + cost::estimate(agents, ContentKind::Prose)
        );
    }

    #[test]
    fn attachments_after_the_first_answer_and_in_sidechains_are_not_listed() {
        let late =
            attachment(json!({ "type": "skill_listing", "content": "- late: after the answer" }));
        let side = sidechain(late.clone());

        let log = summary(&[user(0, "Hi"), side, answer(1, OPUS, 3, 0, 20_000), late]);

        assert_eq!(log.listed_tokens, 0);
    }

    #[test]
    fn a_log_without_attachments_lists_nothing() {
        let log = summary(&[user(0, "Hi"), answer(1, OPUS, 3, 0, 20_000)]);

        assert_eq!(log.listed_tokens, 0);
    }

    #[test]
    fn an_empty_log_tells_nothing() {
        assert_eq!(summarize([]), SessionLog::default());
    }

    #[test]
    fn a_session_is_summarized_from_its_prompt_its_answers_and_its_timestamps() {
        let prompt = "Draft the release notes for 2.4.";
        let log = summary(&[
            user(0, prompt),
            answer(1, OPUS, 3, 1_000, 29_000),
            user(2, "Shorter, please."),
            answer(3, OPUS, 3, 500, 31_500),
        ]);

        assert_eq!(
            log,
            SessionLog {
                title: None,
                first_prompt: Some(prompt.into()),
                started: Some(at(0)),
                ended: Some(at(3)),
                model: Some(OPUS.into()),
                branch: Some("main".into()),
                start_tokens: Some(30_003),
                prompt_tokens: cost::estimate(prompt, ContentKind::Prose),
                listed_tokens: 0,
                peak_tokens: 32_003,
                compactions: 0,
                prompts: 2,
                answers: 2,
            }
        );
    }

    #[test]
    fn the_title_is_the_latest_ai_title() {
        let title = |text: &str| json!({ "type": "ai-title", "aiTitle": text }).to_string();
        let untitled = json!({ "type": "ai-title" }).to_string();

        let log = summary(&[
            user(0, "Hi"),
            title("Draft the notes"),
            title("Draft the 2.4 release notes"),
            untitled,
        ]);

        assert_eq!(log.title.as_deref(), Some("Draft the 2.4 release notes"));
    }

    #[test]
    fn the_branch_is_the_first_one_named() {
        let on = |branch: &str| {
            json!({ "type": "user", "gitBranch": branch, "message": { "content": "Hi" } })
                .to_string()
        };

        let log = summary(&[on(""), on("fix/sync-test"), on("main")]);

        assert_eq!(log.branch.as_deref(), Some("fix/sync-test"));
    }

    #[test]
    fn the_model_is_the_first_answer_that_is_not_synthetic() {
        let log = summary(&[
            user(0, "Hi"),
            answer(1, "<synthetic>", 0, 0, 0),
            answer(2, OPUS, 3, 0, 10_000),
            answer(3, "claude-sonnet-5-5", 3, 0, 12_000),
        ]);

        assert_eq!(log.model.as_deref(), Some(OPUS));
        assert_eq!(log.answers, 2);
        assert_eq!(log.start_tokens, Some(10_003));
    }

    #[test]
    fn a_log_with_only_synthetic_answers_has_no_model_and_no_start() {
        let log = summary(&[user(0, "Hi"), answer(1, "<synthetic>", 0, 0, 0)]);

        assert_eq!(log.model, None);
        assert_eq!(log.start_tokens, None);
        assert_eq!(log.answers, 0);
    }

    #[test]
    fn an_answer_without_usage_counts_for_nothing() {
        let bare = json!({
            "type": "assistant", "message": { "model": OPUS, "content": [] }
        })
        .to_string();

        let log = summary(&[user(0, "Hi"), bare]);

        assert_eq!(log.model, None);
        assert_eq!(log.answers, 0);
    }

    #[test]
    fn the_start_is_the_first_answers_context_even_when_later_ones_carry_more() {
        let log = summary(&[
            user(0, "Hi"),
            answer(1, OPUS, 3, 0, 20_000),
            answer(2, OPUS, 3, 0, 90_000),
        ]);

        assert_eq!(log.start_tokens, Some(20_003));
        assert_eq!(log.peak_tokens, 90_003);
    }

    #[test]
    fn an_answer_before_any_prompt_gives_no_start() {
        let log = summary(&[answer(0, OPUS, 3, 0, 20_000), user(1, "Hi")]);

        assert_eq!(log.model.as_deref(), Some(OPUS));
        assert_eq!(log.start_tokens, None);
    }

    #[test]
    fn a_session_compacted_before_its_first_answer_continues_an_earlier_one() {
        for lines in [
            vec![
                user(0, "Hi"),
                compaction(1, 180_000),
                answer(2, OPUS, 3, 0, 20_000),
            ],
            vec![
                user(0, "Hi"),
                compact_summary(1),
                answer(2, OPUS, 3, 0, 20_000),
            ],
            vec![
                compact_summary(0),
                user(1, "Hi"),
                answer(2, OPUS, 3, 0, 20_000),
            ],
        ] {
            let log = summary(&lines);

            assert_eq!(log.start_tokens, None, "{lines:?}");
            assert_eq!(log.model.as_deref(), Some(OPUS), "{lines:?}");
        }
    }

    #[test]
    fn a_compaction_after_the_first_answer_keeps_the_start_and_counts_its_size_in_the_peak() {
        let log = summary(&[
            user(0, "Hi"),
            answer(1, OPUS, 3, 0, 120_000),
            compaction(2, 236_000),
            compact_summary(3),
            user(4, "Go on."),
            answer(5, OPUS, 3, 0, 25_000),
        ]);

        assert_eq!(log.start_tokens, Some(120_003));
        assert_eq!(log.peak_tokens, 236_000);
        assert_eq!(log.compactions, 1);
        assert_eq!((log.prompts, log.answers), (2, 2));
    }

    #[test]
    fn every_compaction_is_counted() {
        let log = summary(&[
            user(0, "Hi"),
            answer(1, OPUS, 3, 0, 100_000),
            compaction(2, 150_000),
            compaction(3, 160_000),
        ]);

        assert_eq!(log.compactions, 2);
        assert_eq!(log.peak_tokens, 160_000);
    }

    #[test]
    fn the_peak_is_the_fullest_request() {
        let log = summary(&[
            user(0, "Hi"),
            answer(1, OPUS, 3, 0, 20_000),
            answer(2, OPUS, 10, 5_000, 195_000),
            answer(3, OPUS, 3, 0, 30_000),
        ]);

        assert_eq!(log.peak_tokens, 200_010);
    }

    #[test]
    fn sidechain_entries_are_left_out_entirely() {
        let log = summary(&[
            sidechain(user(0, "Search the repository for TODOs.")),
            sidechain(answer(1, "claude-haiku-5", 3, 0, 50_000)),
            user(5, "Hi"),
            answer(6, OPUS, 3, 0, 20_000),
        ]);

        assert_eq!(log.started.as_deref(), Some(at(5).as_str()));
        assert_eq!(log.first_prompt.as_deref(), Some("Hi"));
        assert_eq!(log.model.as_deref(), Some(OPUS));
        assert_eq!(log.peak_tokens, 20_003);
        assert_eq!((log.prompts, log.answers), (1, 1));
    }

    #[test]
    fn tool_results_and_meta_entries_are_not_prompts() {
        let tool_result = json!({
            "type": "user",
            "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_demo_0", "content": "3 matches" }
            ] }
        })
        .to_string();
        let meta = json!({
            "type": "user", "isMeta": true,
            "message": { "role": "user", "content": "Caveat: the messages below were generated by the user." }
        })
        .to_string();

        let log = summary(&[tool_result, meta, user(0, "Hi")]);

        assert_eq!(log.first_prompt.as_deref(), Some("Hi"));
        assert_eq!(log.prompts, 1);
    }

    #[test]
    fn a_prompt_of_text_parts_joins_them_and_a_blank_one_is_no_prompt() {
        let parts = json!({
            "type": "user",
            "message": { "role": "user", "content": [
                { "type": "text", "text": "Rename the command." },
                { "type": "image", "source": {} },
                { "type": "text", "text": "Keep the shortcut." }
            ] }
        })
        .to_string();

        let log = summary(&[user(0, "   "), parts]);

        assert_eq!(
            log.first_prompt.as_deref(),
            Some("Rename the command.\nKeep the shortcut.")
        );
        assert_eq!(log.prompts, 1);
    }

    #[test]
    fn the_first_prompts_size_is_estimated_from_that_prompt_only() {
        let first = "Explain why the sync test fails every few runs.";

        let log = summary(&[user(0, first), user(1, &"More detail. ".repeat(200))]);

        assert_eq!(log.prompt_tokens, cost::estimate(first, ContentKind::Prose));
        assert_eq!(log.prompts, 2);
    }

    #[test]
    fn lines_that_are_no_entries_are_skipped() {
        let log = summary(&[
            "not json at all".into(),
            String::new(),
            "[1, 2, 3]".into(),
            r#"{"type": 5}"#.into(),
            r#"{"type":"assistant","message":{"model":"claude-opus-5-5","usage":{"input_tokens":"many"}}}"#.into(),
            user(0, "Hi"),
            "{\"type\":\"user\"".into(),
            answer(1, OPUS, 3, 0, 20_000),
        ]);

        assert_eq!(log.first_prompt.as_deref(), Some("Hi"));
        assert_eq!(log.start_tokens, Some(20_003));
        assert_eq!((log.prompts, log.answers), (1, 1));
    }

    #[test]
    fn surrounding_whitespace_on_a_line_is_ignored() {
        let padded = format!("  {}  \r", user(0, "Hi"));

        let log = summarize([padded.as_str()]);

        assert_eq!(log.first_prompt.as_deref(), Some("Hi"));
    }
}
