//! Claude Code's session logs (`<profile>/projects/<project>/<session>.jsonl`), read in place and never written:
//! which model sessions really ran on, how big their context got and what their first request carried.

pub mod commands;
pub mod export;
pub mod log;
pub mod transcript;
pub mod turns;
pub mod view;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::SystemTime;

use crate::claude_paths::Profile;
use crate::cost::CONTEXT_WINDOWS;
use crate::lock::MutexExt;

pub use log::{SessionLog, summarize};

/// Logs up to this size are read whole; of a larger one only the start and the end.
const WHOLE_LOG_BYTES: u64 = 24 << 20;
const HEAD_BYTES: u64 = 2 << 20;
const TAIL_BYTES: u64 = 8 << 20;
/// How many of the profile's latest logs tell whether a model runs with the large window.
const RECENT_LOGS: usize = 12;
/// How many of the project's latest logs are tried for one that says which model it ran on.
const PROJECT_LOGS: usize = 5;
/// A measured core below this is no measure: the log carried less than its own listings estimate.
const MIN_MEASURED_CORE: u32 = 2_000;
/// How many past sessions the Sessions page lists.
pub const LISTED_LOGS: usize = 200;
/// Each worker holds one log's text (up to `WHOLE_LOG_BYTES`) while it summarizes it.
const MAX_SUMMARY_WORKERS: usize = 8;

/// What the latest session logs say about the sessions of an environment.
#[derive(Debug, Clone, PartialEq)]
pub struct Observed {
    /// The model the latest session ran on: `claude-opus-5-5`.
    pub model: String,
    /// A recent session on that model carried more than the smallest window, so it runs with the largest.
    pub large_window: bool,
    /// What the open project's latest session started with, its first prompt left out; `None` without a
    /// project or when that session continued an earlier one.
    pub start_tokens: Option<u32>,
    /// When the latest session started (RFC 3339).
    pub started: Option<String>,
    /// Claude Code's own share as the open project's latest session measured it (`measured_core`).
    pub core_tokens: Option<u32>,
}

/// A log's modification time and size when it was summarized, and its summary.
type CachedLog = (SystemTime, u64, Arc<SessionLog>);

/// Summaries of the logs read so far, kept while a log's size and modification time stay the same.
#[derive(Default)]
pub struct LogCache {
    logs: Mutex<HashMap<PathBuf, CachedLog>>,
}

impl LogCache {
    /// The summary of the log at `path`; `None` when it can't be read.
    pub fn summary(&self, path: &Path) -> Option<Arc<SessionLog>> {
        let meta = fs::metadata(path).ok()?;
        let (modified, len) = (meta.modified().ok()?, meta.len());
        if let Some((cached_modified, cached_len, log)) = self.logs.lock_unpoisoned().get(path)
            && (*cached_modified, *cached_len) == (modified, len)
        {
            return Some(log.clone());
        }
        let text = read_capped(path, len)?;
        let log = Arc::new(summarize(text.lines().filter(|line| worth_parsing(line))));
        self.logs
            .lock_unpoisoned()
            .insert(path.to_path_buf(), (modified, len, log.clone()));
        Some(log)
    }

    /// The summary of each of `paths`, in their order. Logs not summarized yet are megabytes each, so they are
    /// read side by side.
    pub fn summaries(&self, paths: &[PathBuf]) -> Vec<Option<Arc<SessionLog>>> {
        let next = AtomicUsize::new(0);
        let found: Mutex<Vec<Option<Arc<SessionLog>>>> = Mutex::new(vec![None; paths.len()]);
        let workers = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(MAX_SUMMARY_WORKERS)
            .min(paths.len());
        thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(index) else {
                            break;
                        };
                        let summary = self.summary(path);
                        found.lock_unpoisoned()[index] = summary;
                    }
                });
            }
        });
        found.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the logs of `profile` say about its sessions in `project`, or in any folder without one.
    pub fn observe(&self, profile: &Profile, project: Option<&Path>) -> Option<Observed> {
        let recent = latest_logs(&profile.projects_dir(), RECENT_LOGS);
        let candidates = match project {
            Some(project) => logs_in(&profile.project_dir(project), PROJECT_LOGS),
            None => recent.iter().take(PROJECT_LOGS).cloned().collect(),
        };
        let latest = candidates
            .iter()
            .filter_map(|path| self.summary(path))
            .find(|log| log.model.is_some())?;
        let model = latest.model.clone()?;
        let large_window = candidates
            .iter()
            .chain(&recent)
            .filter_map(|path| self.summary(path))
            .any(|log| ran_large(&log, &model));
        // What a session started with only measures the environment of its own project.
        let in_project = project.is_some();
        Some(Observed {
            model,
            large_window,
            start_tokens: latest
                .start_tokens
                .filter(|_| in_project)
                .map(|start| start.saturating_sub(latest.prompt_tokens)),
            started: latest.started.clone(),
            core_tokens: measured_core(&latest).filter(|_| in_project),
        })
    }

    /// Whether one of the profile's latest logs on `model` carried more than the smallest window.
    pub fn has_large_window(&self, profile: &Profile, model: &str) -> bool {
        latest_logs(&profile.projects_dir(), RECENT_LOGS)
            .iter()
            .filter_map(|path| self.summary(path))
            .any(|log| ran_large(&log, model))
    }
}

/// Claude Code's own share as `log` measured it: what its first request carried, less the first prompt and what
/// its instructions files, listings and MCP tool names add (`SessionLog::listed_tokens`).
pub fn measured_core(log: &SessionLog) -> Option<u32> {
    log.start_tokens
        .map(|start| {
            start
                .saturating_sub(log.prompt_tokens)
                .saturating_sub(log.listed_tokens)
        })
        .filter(|core| *core >= MIN_MEASURED_CORE)
}

fn ran_large(log: &SessionLog, model: &str) -> bool {
    log.model.as_deref() == Some(model) && log.peak_tokens > CONTEXT_WINDOWS[0]
}

/// The logs of `project` on `profile` (of every folder without one), newest first, at most `limit`.
pub fn session_logs(profile: &Profile, project: Option<&Path>, limit: usize) -> Vec<PathBuf> {
    match project {
        Some(project) => logs_in(&profile.project_dir(project), limit),
        None => latest_logs(&profile.projects_dir(), limit),
    }
}

/// The log of the session `id` among `session_logs`.
pub fn find_log(profile: &Profile, project: Option<&Path>, id: &str) -> Option<PathBuf> {
    session_logs(profile, project, usize::MAX)
        .into_iter()
        .find(|path| session_id(path).as_deref() == Some(id))
}

/// A log's session id: its file name without `.jsonl`.
pub fn session_id(path: &Path) -> Option<String> {
    path.file_stem()?.to_str().map(str::to_string)
}

/// Session ids are UUIDs; anything else never names a log (or reaches `claude --resume`).
pub fn is_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// The text of a log to read in full; a very large one only from its start and end.
pub fn read_log(path: &Path) -> Option<String> {
    let len = fs::metadata(path).ok()?.len();
    read_capped(path, len)
}

/// Tool results come back as user entries and make up most of a log; nothing summarized is in them. Only a
/// structural `"type":"tool_result"` counts: in a typed prompt its quotes would be escaped.
fn worth_parsing(line: &str) -> bool {
    !line.contains("\"type\":\"tool_result\"")
}

/// The text of a log; of a large one its start and end, cut at whole lines.
fn read_capped(path: &Path, len: u64) -> Option<String> {
    if len <= WHOLE_LOG_BYTES {
        return fs::read(path)
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    }
    let mut file = File::open(path).ok()?;
    let mut head = vec![0; HEAD_BYTES as usize];
    file.read_exact(&mut head).ok()?;
    file.seek(SeekFrom::Start(len - TAIL_BYTES)).ok()?;
    let mut tail = Vec::with_capacity(TAIL_BYTES as usize);
    file.read_to_end(&mut tail).ok()?;
    let head = String::from_utf8_lossy(&head);
    let tail = String::from_utf8_lossy(&tail);
    let head = head.rsplit_once('\n').map_or("", |(whole, _)| whole);
    let tail = tail.split_once('\n').map_or("", |(_, whole)| whole);
    Some(format!("{head}\n{tail}"))
}

/// The newest `limit` logs directly in `dir`, newest first.
fn logs_in(dir: &Path, limit: usize) -> Vec<PathBuf> {
    newest(dated_logs(dir), limit)
}

/// The newest `limit` logs of every project folder in `projects`, newest first.
fn latest_logs(projects: &Path, limit: usize) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(projects) else {
        return Vec::new();
    };
    let all = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .flat_map(|dir| dated_logs(&dir))
        .collect();
    newest(all, limit)
}

fn dated_logs(dir: &Path) -> Vec<(SystemTime, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect()
}

fn newest(mut logs: Vec<(SystemTime, PathBuf)>, limit: usize) -> Vec<PathBuf> {
    logs.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    logs.into_iter().take(limit).map(|(_, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{ContentKind, estimate};
    use crate::test_support::temp_config_dir;

    const OPUS: &str = "claude-opus-5-5";
    const SONNET: &str = "claude-sonnet-5-5";
    const PROMPT: &str = "Draft the release notes for 2.4.";

    struct World {
        _dir: tempfile::TempDir,
        profile: Profile,
        project: PathBuf,
        other_project: PathBuf,
        now: SystemTime,
    }

    fn world() -> World {
        let dir = temp_config_dir();
        let paths = ClaudePaths::in_world(dir.path());
        let projects = paths.home().join("Projects");
        World {
            profile: paths.default_profile(),
            project: projects.join("northwind-notes"),
            other_project: projects.join("acme-api"),
            now: SystemTime::now(),
            _dir: dir,
        }
    }

    fn entry_user(prompt: &str) -> String {
        json!({
            "type": "user", "timestamp": "2026-11-10T09:00:00Z", "gitBranch": "main",
            "message": { "role": "user", "content": prompt }
        })
        .to_string()
    }

    /// The summary Claude Code writes first in a session that continues a compacted one.
    fn compacted_entry() -> String {
        json!({
            "type": "user", "isCompactSummary": true, "timestamp": "2026-11-10T09:00:00Z",
            "message": { "role": "user", "content": "Summary of the conversation so far." }
        })
        .to_string()
    }

    fn entry_answer(model: &str, context: u32) -> String {
        json!({
            "type": "assistant", "timestamp": "2026-11-10T09:05:00Z",
            "message": {
                "role": "assistant", "model": model, "content": [{ "type": "text", "text": "Done." }],
                "usage": { "input_tokens": context, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        })
        .to_string()
    }

    /// A log: `prompt`, an answer carrying `start` tokens and, when given, a later one carrying `peak`.
    fn log_text(model: &str, start: u32, peak: Option<u32>) -> String {
        let mut lines = vec![entry_user(PROMPT), entry_answer(model, start)];
        lines.extend(peak.map(|peak| entry_answer(model, peak)));
        lines.join("\n") + "\n"
    }

    impl World {
        fn add_log(&self, project: &Path, id: &str, text: &str, minutes_ago: u64) -> PathBuf {
            let dir = self.profile.project_dir(project);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join(format!("{id}.jsonl"));
            fs::write(&path, text).unwrap();
            self.age(&path, minutes_ago);
            path
        }

        fn age(&self, path: &Path, minutes_ago: u64) {
            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(self.now - Duration::from_secs(minutes_ago * 60))
                .unwrap();
        }

        fn observe(&self, project: Option<&Path>) -> Option<Observed> {
            LogCache::default().observe(&self.profile, project)
        }
    }

    #[test]
    fn a_profile_without_logs_has_nothing_to_observe() {
        let world = world();

        assert_eq!(world.observe(None), None);
        assert_eq!(world.observe(Some(&world.project)), None);
    }

    #[test]
    fn logs_without_an_answer_from_a_model_have_nothing_to_observe() {
        let world = world();
        world.add_log(&world.project, "a", &(entry_user(PROMPT) + "\n"), 10);
        world.add_log(
            &world.project,
            "b",
            &(entry_answer("<synthetic>", 0) + "\n"),
            20,
        );

        assert_eq!(world.observe(Some(&world.project)), None);
    }

    #[test]
    fn the_latest_log_of_the_project_decides_the_model() {
        let world = world();
        world.add_log(
            &world.project,
            "older",
            &log_text(SONNET, 20_000, None),
            120,
        );
        world.add_log(&world.project, "latest", &log_text(OPUS, 20_000, None), 5);
        world.add_log(
            &world.other_project,
            "newest-elsewhere",
            &log_text(SONNET, 20_000, None),
            1,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(observed.model, OPUS);
    }

    #[test]
    fn without_a_project_the_latest_log_of_any_project_decides_the_model() {
        let world = world();
        world.add_log(&world.project, "a", &log_text(OPUS, 20_000, None), 60);
        world.add_log(
            &world.other_project,
            "b",
            &log_text(SONNET, 20_000, None),
            1,
        );

        let observed = world.observe(None).unwrap();

        assert_eq!(observed.model, SONNET);
    }

    #[test]
    fn a_latest_log_without_a_model_gives_way_to_the_next_one_that_has_one() {
        let world = world();
        world.add_log(&world.project, "older", &log_text(OPUS, 20_000, None), 60);
        world.add_log(&world.project, "latest", &(entry_user(PROMPT) + "\n"), 1);

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(observed.model, OPUS);
    }

    #[test]
    fn a_session_that_peaked_above_200k_means_the_large_window() {
        let world = world();
        world.add_log(
            &world.project,
            "latest",
            &log_text(OPUS, 20_000, Some(236_000)),
            5,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        assert!(observed.large_window);
    }

    #[test]
    fn a_session_at_exactly_200k_does_not_mean_the_large_window() {
        let world = world();
        world.add_log(
            &world.project,
            "latest",
            &log_text(OPUS, 20_000, Some(200_000)),
            5,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        assert!(!observed.large_window);
    }

    #[test]
    fn another_recent_session_on_the_same_model_in_the_project_shows_the_large_window() {
        let world = world();
        world.add_log(
            &world.project,
            "older",
            &log_text(OPUS, 20_000, Some(236_000)),
            600,
        );
        world.add_log(
            &world.project,
            "latest",
            &log_text(OPUS, 20_000, Some(30_000)),
            5,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        assert!(observed.large_window);
    }

    #[test]
    fn a_recent_session_on_the_same_model_in_another_project_shows_the_large_window() {
        let world = world();
        world.add_log(
            &world.other_project,
            "big",
            &log_text(OPUS, 20_000, Some(236_000)),
            600,
        );
        world.add_log(&world.project, "latest", &log_text(OPUS, 20_000, None), 5);

        assert!(world.observe(Some(&world.project)).unwrap().large_window);
        assert!(world.observe(None).unwrap().large_window);
    }

    #[test]
    fn a_big_session_on_another_model_does_not_show_the_large_window() {
        let world = world();
        world.add_log(
            &world.other_project,
            "big",
            &log_text(SONNET, 20_000, Some(236_000)),
            600,
        );
        world.add_log(
            &world.project,
            "latest",
            &log_text(OPUS, 20_000, Some(30_000)),
            5,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        assert!(!observed.large_window);
    }

    #[test]
    fn only_the_twelve_latest_logs_of_the_profile_tell_about_the_large_window() {
        let world = world();
        world.add_log(
            &world.other_project,
            "big",
            &log_text(OPUS, 20_000, Some(236_000)),
            10_000,
        );
        for number in 0..12 {
            world.add_log(
                &world.project,
                &format!("small-{number}"),
                &log_text(OPUS, 20_000, None),
                number + 1,
            );
        }

        let observed = world.observe(Some(&world.project)).unwrap();

        assert!(!observed.large_window);
    }

    #[test]
    fn the_start_is_what_the_first_request_carried_less_the_first_prompt() {
        let world = world();
        world.add_log(&world.project, "latest", &log_text(OPUS, 27_000, None), 5);

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(
            observed.start_tokens,
            Some(27_000 - estimate(PROMPT, ContentKind::Prose))
        );
    }

    #[test]
    fn without_a_project_there_is_no_start() {
        let world = world();
        world.add_log(&world.project, "latest", &log_text(OPUS, 27_000, None), 5);

        let observed = world.observe(None).unwrap();

        assert_eq!(observed.start_tokens, None);
    }

    #[test]
    fn a_latest_session_that_continues_an_earlier_one_has_no_start() {
        let world = world();
        let text = [
            compacted_entry(),
            entry_user(PROMPT),
            entry_answer(OPUS, 27_000),
        ]
        .join("\n")
            + "\n";
        world.add_log(&world.project, "latest", &text, 5);

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(observed.model, OPUS);
        assert_eq!(observed.start_tokens, None);
    }

    #[test]
    fn the_observation_carries_when_the_session_started() {
        let world = world();
        world.add_log(&world.project, "latest", &log_text(OPUS, 27_000, None), 5);

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(observed.started.as_deref(), Some("2026-11-10T09:00:00Z"));
    }

    /// A log whose first request carried `start` tokens and whose attachments list `instructions`.
    fn listing_log(start: u32, instructions: &str) -> String {
        let attachment = json!({
            "type": "attachment", "timestamp": "2026-11-10T09:00:00Z",
            "attachment": { "type": "instructions", "files": [
                { "type": "User", "path": "~/.claude/CLAUDE.md", "content": instructions }
            ] }
        })
        .to_string();
        [entry_user(PROMPT), attachment, entry_answer(OPUS, start)].join("\n") + "\n"
    }

    #[test]
    fn the_core_is_the_start_less_the_prompt_and_what_the_attachments_list() {
        let world = world();
        let instructions = "Answer briefly. ".repeat(100);
        world.add_log(
            &world.project,
            "latest",
            &listing_log(27_000, &instructions),
            5,
        );

        let observed = world.observe(Some(&world.project)).unwrap();

        let listed = estimate(&instructions, ContentKind::Prose);
        assert!(listed > 0);
        assert_eq!(
            observed.core_tokens,
            Some(27_000 - estimate(PROMPT, ContentKind::Prose) - listed)
        );
    }

    #[test]
    fn the_core_does_not_depend_on_the_environments_items() {
        let world = world();
        world.add_log(&world.project, "latest", &log_text(OPUS, 27_000, None), 5);

        let first = world.observe(Some(&world.project)).unwrap();
        fs::create_dir_all(world.project.join(".claude/rules")).unwrap();
        fs::write(
            world.project.join(".claude/rules/style.md"),
            "Answer briefly.".repeat(500),
        )
        .unwrap();
        let second = world.observe(Some(&world.project)).unwrap();

        assert_eq!(first.core_tokens, second.core_tokens);
        assert!(first.core_tokens.is_some());
    }

    #[test]
    fn without_a_project_there_is_no_measured_core() {
        let world = world();
        world.add_log(&world.project, "latest", &log_text(OPUS, 27_000, None), 5);

        let observed = world.observe(None).unwrap();

        assert_eq!(observed.core_tokens, None);
    }

    #[test]
    fn a_latest_session_that_continues_an_earlier_one_has_no_measured_core() {
        let world = world();
        let text = [
            compacted_entry(),
            entry_user(PROMPT),
            entry_answer(OPUS, 27_000),
        ]
        .join("\n")
            + "\n";
        world.add_log(&world.project, "latest", &text, 5);

        assert_eq!(
            world.observe(Some(&world.project)).unwrap().core_tokens,
            None
        );
    }

    #[test]
    fn a_core_below_2000_tokens_is_no_measurement() {
        let log = |start_tokens: Option<u32>, prompt_tokens: u32, listed_tokens: u32| SessionLog {
            start_tokens,
            prompt_tokens,
            listed_tokens,
            ..SessionLog::default()
        };

        for (start, prompt, listed, expected) in [
            (Some(20_000), 100, 4_900, Some(15_000)),
            (Some(7_000), 0, 5_000, Some(2_000)),
            (Some(7_000), 0, 5_001, None),
            (Some(7_000), 1_000, 4_500, None),
            (Some(1_000), 10, 0, None),
            (Some(7_000), 0, 9_000, None),
            (Some(7_000), 0, 0, Some(7_000)),
            (None, 0, 0, None),
        ] {
            assert_eq!(
                measured_core(&log(start, prompt, listed)),
                expected,
                "{start:?} {prompt} {listed}"
            );
        }
    }

    #[test]
    fn files_that_are_no_session_logs_are_ignored() {
        let world = world();
        let dir = world.profile.project_dir(&world.project);
        fs::create_dir_all(dir.join("memory")).unwrap();
        fs::write(dir.join("memory/MEMORY.md"), "- Notes").unwrap();
        fs::write(dir.join("notes.txt"), log_text(SONNET, 20_000, None)).unwrap();
        world.add_log(&world.project, "latest", &log_text(OPUS, 20_000, None), 5);

        let observed = world.observe(Some(&world.project)).unwrap();

        assert_eq!(observed.model, OPUS);
    }

    #[test]
    fn a_summary_is_read_again_once_the_log_changes() {
        let world = world();
        let cache = LogCache::default();
        let path = world.add_log(&world.project, "latest", &log_text(OPUS, 20_000, None), 5);
        assert_eq!(cache.summary(&path).unwrap().peak_tokens, 20_000);

        fs::write(&path, log_text(OPUS, 20_000, Some(90_000))).unwrap();

        assert_eq!(cache.summary(&path).unwrap().peak_tokens, 90_000);
    }

    #[test]
    fn a_log_that_cannot_be_read_has_no_summary() {
        let world = world();

        let missing = LogCache::default().summary(&world.profile.projects_dir().join("gone.jsonl"));

        assert_eq!(missing, None);
    }

    #[test]
    fn summaries_come_back_one_per_path_in_order_with_none_for_a_missing_log() {
        let world = world();
        let cache = LogCache::default();
        let first = world.add_log(&world.project, "first", &log_text(OPUS, 20_000, None), 5);
        let gone = world.profile.projects_dir().join("gone.jsonl");
        let second = world.add_log(
            &world.project,
            "second",
            &log_text(OPUS, 20_000, Some(90_000)),
            6,
        );
        let paths = [first, gone, second];

        let found = cache.summaries(&paths);

        assert_eq!(found.len(), 3);
        assert_eq!(found[1], None);
        for (path, summary) in paths.iter().zip(&found) {
            assert_eq!(*summary, cache.summary(path), "{}", path.display());
        }
        assert_eq!(found[0].as_ref().unwrap().peak_tokens, 20_000);
        assert_eq!(found[2].as_ref().unwrap().peak_tokens, 90_000);
    }

    #[test]
    fn no_paths_have_no_summaries() {
        assert_eq!(LogCache::default().summaries(&[]), Vec::new());
    }

    #[test]
    fn tool_results_do_not_count_as_prompts() {
        let world = world();
        let tool_result = json!({
            "type": "user",
            "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_demo_0", "content": "3 matches" }
            ] }
        })
        .to_string();
        let text = [entry_user(PROMPT), entry_answer(OPUS, 20_000), tool_result].join("\n") + "\n";
        let path = world.add_log(&world.project, "latest", &text, 5);

        let log = LogCache::default().summary(&path).unwrap();

        assert_eq!(log.prompts, 1);
    }

    #[test]
    fn a_very_large_log_is_summarized_from_its_start_and_its_end() {
        let world = world();
        let dir = world.profile.project_dir(&world.project);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("long.jsonl");
        let mut file = File::create(&path).unwrap();
        writeln!(file, "{}", entry_user(PROMPT)).unwrap();
        writeln!(file, "{}", entry_answer(OPUS, 27_000)).unwrap();
        let filler = format!("{}\n", "x".repeat(99));
        for _ in 0..(26 << 20) / filler.len() {
            file.write_all(filler.as_bytes()).unwrap();
        }
        writeln!(file, "{}", entry_answer(OPUS, 250_000)).unwrap();
        drop(file);

        let log = LogCache::default().summary(&path).unwrap();

        assert_eq!(log.model.as_deref(), Some(OPUS));
        assert_eq!(log.first_prompt.as_deref(), Some(PROMPT));
        assert_eq!(log.start_tokens, Some(27_000));
        assert_eq!(log.peak_tokens, 250_000);
        assert_eq!(log.answers, 2);
    }

    #[test]
    fn a_prompt_that_quotes_a_tool_result_is_still_a_prompt() {
        let world = world();
        let quoting = entry_user(r#"Why does "type":"tool_result" show up in the log?"#);
        let path = world.add_log(&world.project, "latest", &(quoting + "\n"), 5);

        let log = LogCache::default().summary(&path).unwrap();

        assert_eq!(log.prompts, 1);
    }

    #[test]
    fn session_ids_are_hex_digits_and_dashes_of_a_sane_length() {
        for (id, expected) in [
            ("4c5d6e7f-8a9b-4c0d-9e1f-2a3b4c5d6e7f", true),
            ("ABCDEF-0123", true),
            ("abc123", true),
            ("a".repeat(64).as_str(), true),
            ("a".repeat(65).as_str(), false),
            ("", false),
            ("g1", false),
            ("a b", false),
            ("../etc/passwd", false),
            ("abc'; rm -rf ~; '", false),
            ("abc\n", false),
        ] {
            assert_eq!(is_session_id(id), expected, "{id:?}");
        }
    }

    #[test]
    fn a_logs_session_id_is_its_file_name_without_the_extension() {
        assert_eq!(
            session_id(Path::new(
                "/w/.claude/projects/-home-Projects-app/4c5d6e7f.jsonl"
            )),
            Some("4c5d6e7f".into())
        );
        assert_eq!(session_id(Path::new("/")), None);
    }

    fn ids(paths: &[PathBuf]) -> Vec<String> {
        paths.iter().filter_map(|path| session_id(path)).collect()
    }

    #[test]
    fn a_projects_session_logs_are_listed_newest_first_up_to_the_limit() {
        let world = world();
        world.add_log(&world.project, "aa", &log_text(OPUS, 20_000, None), 300);
        world.add_log(&world.project, "bb", &log_text(OPUS, 20_000, None), 10);
        world.add_log(&world.project, "cc", &log_text(OPUS, 20_000, None), 100);
        world.add_log(&world.other_project, "dd", &log_text(OPUS, 20_000, None), 1);

        let all = session_logs(&world.profile, Some(&world.project), 10);
        let two = session_logs(&world.profile, Some(&world.project), 2);

        assert_eq!(ids(&all), ["bb", "cc", "aa"]);
        assert_eq!(ids(&two), ["bb", "cc"]);
    }

    #[test]
    fn without_a_project_the_logs_of_every_folder_are_listed_together() {
        let world = world();
        world.add_log(&world.project, "aa", &log_text(OPUS, 20_000, None), 300);
        world.add_log(
            &world.other_project,
            "bb",
            &log_text(OPUS, 20_000, None),
            10,
        );
        world.add_log(&world.project, "cc", &log_text(OPUS, 20_000, None), 100);

        let all = session_logs(&world.profile, None, 10);

        assert_eq!(ids(&all), ["bb", "cc", "aa"]);
    }

    #[test]
    fn a_project_without_a_folder_has_no_session_logs() {
        let world = world();

        assert_eq!(
            session_logs(&world.profile, Some(&world.project), 10),
            Vec::<PathBuf>::new()
        );
        assert_eq!(
            session_logs(&world.profile, None, 10),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn session_logs_leave_out_files_that_are_no_logs() {
        let world = world();
        let dir = world.profile.project_dir(&world.project);
        fs::create_dir_all(dir.join("memory")).unwrap();
        fs::write(dir.join("memory/MEMORY.md"), "- Notes").unwrap();
        fs::write(dir.join("notes.txt"), "x").unwrap();
        world.add_log(&world.project, "aa", &log_text(OPUS, 20_000, None), 5);

        assert_eq!(
            ids(&session_logs(&world.profile, Some(&world.project), 10)),
            ["aa"]
        );
    }

    #[test]
    fn a_log_is_found_by_its_session_id_in_the_project_or_in_any_folder() {
        let world = world();
        let mine = world.add_log(&world.project, "aa", &log_text(OPUS, 20_000, None), 5);
        let theirs = world.add_log(&world.other_project, "bb", &log_text(OPUS, 20_000, None), 5);

        assert_eq!(
            find_log(&world.profile, Some(&world.project), "aa"),
            Some(mine)
        );
        assert_eq!(find_log(&world.profile, None, "bb"), Some(theirs));
    }

    #[test]
    fn a_log_of_another_project_or_an_unknown_id_is_not_found() {
        let world = world();
        world.add_log(&world.other_project, "bb", &log_text(OPUS, 20_000, None), 5);

        assert_eq!(find_log(&world.profile, Some(&world.project), "bb"), None);
        assert_eq!(find_log(&world.profile, None, "cc"), None);
    }

    #[test]
    fn a_log_is_read_in_full_and_a_missing_one_is_not() {
        let world = world();
        let text = log_text(OPUS, 20_000, Some(90_000));
        let path = world.add_log(&world.project, "aa", &text, 5);

        assert_eq!(read_log(&path), Some(text));
        assert_eq!(read_log(&path.with_file_name("gone.jsonl")), None);
    }

    #[test]
    fn a_recent_big_session_on_the_model_means_the_profile_has_the_large_window_for_it() {
        let world = world();
        world.add_log(
            &world.other_project,
            "big",
            &log_text(OPUS, 20_000, Some(236_000)),
            600,
        );
        world.add_log(&world.project, "small", &log_text(SONNET, 20_000, None), 5);
        let cache = LogCache::default();

        assert!(cache.has_large_window(&world.profile, OPUS));
        assert!(!cache.has_large_window(&world.profile, SONNET));
        assert!(!cache.has_large_window(&world.profile, "claude-haiku-5"));
    }

    #[test]
    fn a_profile_without_logs_has_no_large_window() {
        let world = world();

        assert!(!LogCache::default().has_large_window(&world.profile, OPUS));
    }
}
