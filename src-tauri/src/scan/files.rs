//! Reading Claude Code's files for a scan: a missing file is nothing, an unreadable or unparsable one a
//! problem; folders are walked in name order.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value};

use super::Scan;
use super::item::{Problem, ProblemKind};

impl Scan {
    /// The file's text; `None` when it's missing, or unreadable (recorded as a problem).
    pub(super) fn read_text(&mut self, path: &Path) -> Option<String> {
        match fs::read(path) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                self.problem(Problem::new(
                    path,
                    ProblemKind::Unreadable,
                    format!("Can't read it: {e}"),
                ));
                None
            }
        }
    }

    /// The file's JSON object; `None` when it's missing, unreadable or no JSON object (recorded as a problem).
    pub(super) fn read_json(&mut self, path: &Path) -> Option<Map<String, Value>> {
        let text = self.read_text(path)?;
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => Some(map),
            Ok(_) => {
                self.problem(Problem::new(
                    path,
                    ProblemKind::InvalidJson,
                    "It isn't a JSON object",
                ));
                None
            }
            Err(e) => {
                self.problem(Problem::new(
                    path,
                    ProblemKind::InvalidJson,
                    format!("It isn't valid JSON: {e}"),
                ));
                None
            }
        }
    }

    pub(super) fn problem(&mut self, problem: Problem) {
        self.problems.push(problem);
    }
}

/// Files below `dir` (at most `max_depth` folders deep; 0 = only `dir` itself) whose name `wanted` accepts, in
/// name order. Hidden folders are left out; a missing `dir` has no files.
pub(super) fn walk(dir: &Path, max_depth: usize, wanted: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    walk_limited(dir, max_depth, usize::MAX, wanted, &|_| false)
}

/// Like `walk`, but also leaves out the folders `skip_dir` names and stops after looking at `budget` entries,
/// for folders that may be huge.
pub fn walk_limited(
    dir: &Path,
    max_depth: usize,
    budget: usize,
    wanted: &dyn Fn(&str) -> bool,
    skip_dir: &dyn Fn(&str) -> bool,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut left = budget;
    walk_into(dir, max_depth, wanted, skip_dir, &mut found, &mut left);
    found
}

fn walk_into(
    dir: &Path,
    depth_left: usize,
    wanted: &dyn Fn(&str) -> bool,
    skip_dir: &dyn Fn(&str) -> bool,
    found: &mut Vec<PathBuf>,
    budget: &mut usize,
) {
    for (name, path, is_dir) in entries(dir) {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        if is_dir {
            if depth_left > 0 && !name.starts_with('.') && !skip_dir(&name) {
                walk_into(&path, depth_left - 1, wanted, skip_dir, found, budget);
            }
        } else if wanted(&name) {
            found.push(path);
        }
    }
}

/// The folders directly in `dir`, in name order.
pub(super) fn subfolders(dir: &Path) -> Vec<(String, PathBuf)> {
    entries(dir)
        .into_iter()
        .filter(|(name, _, is_dir)| *is_dir && !name.starts_with('.'))
        .map(|(name, path, _)| (name, path))
        .collect()
}

/// Every file below `dir` outside hidden and dependency folders, in name order: a skill's other files.
pub(super) fn all_files(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    walk_limited(
        dir,
        max_depth,
        usize::MAX,
        &|name| !name.starts_with('.'),
        &|name| super::SKIPPED_FOLDERS.contains(&name),
    )
}

/// `(name, path, is folder)` of each entry, following symlinks, in name order.
fn entries(dir: &Path) -> Vec<(String, PathBuf, bool)> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries: Vec<(String, PathBuf, bool)> = read
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            let is_dir = fs::metadata(&path).is_ok_and(|meta| meta.is_dir());
            (
                entry.file_name().to_string_lossy().into_owned(),
                path,
                is_dir,
            )
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
}

/// When the file last changed, in milliseconds since the epoch.
pub(super) fn modified_ms(path: &Path) -> Option<i64> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    let millis = modified.duration_since(UNIX_EPOCH).ok()?.as_millis();
    i64::try_from(millis).ok()
}

pub(super) fn is_markdown(name: &str) -> bool {
    name.ends_with(".md") && !name.starts_with('.')
}

/// `file` relative to `dir`, with `/` between folders.
pub(super) fn relative_slug(dir: &Path, file: &Path) -> String {
    file.strip_prefix(dir)
        .unwrap_or(file)
        .to_string_lossy()
        .into_owned()
}

/// The file name without `.md`.
pub(super) fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The JSON object in `path`, or `None` without recording anything: for a file another source reports on.
pub(super) fn json_quietly(path: &Path) -> Option<Map<String, Value>> {
    match serde_json::from_slice(&fs::read(path).ok()?).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}
