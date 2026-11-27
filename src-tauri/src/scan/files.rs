//! Reading Claude Code's files for a scan: a missing file is nothing, an unreadable or unparsable one a
//! problem; folders are walked in name order.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value};

use super::Scan;
use super::item::{Problem, ProblemKind};

/// No file Claude Code loads comes near this; a larger one is left unread instead of filling the memory.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The bytes of the regular file at `path` (links followed). A device, a pipe or a file over `MAX_FILE_BYTES`
/// is an error: files in a cloned project name what gets read here, and reading those would never end.
pub(super) fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other("it isn't a regular file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::other(format!(
            "it is larger than {} MB",
            MAX_FILE_BYTES >> 20
        )));
    }
    Ok(bytes)
}

impl Scan {
    /// The file's text; `None` when it's missing, or unreadable (recorded as a problem).
    pub(super) fn read_text(&mut self, path: &Path) -> Option<String> {
        match read_file(path) {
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
            // The entry's own type is free; only a link needs a second look at what it points to.
            let is_dir = match entry.file_type() {
                Ok(kind) if !kind.is_symlink() => kind.is_dir(),
                _ => fs::metadata(&path).is_ok_and(|meta| meta.is_dir()),
            };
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
pub fn json_quietly(path: &Path) -> Option<Map<String, Value>> {
    match serde_json::from_slice(&read_file(path).ok()?).ok()? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn dev_zero_link(dir: &Path) -> PathBuf {
        let link = dir.join("endless.md");
        symlink("/dev/zero", &link).unwrap();
        link
    }

    #[test]
    fn a_regular_file_and_a_link_to_one_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("CLAUDE.md");
        let link = dir.path().join("linked.md");
        fs::write(&file, "Be brief.").unwrap();
        symlink(&file, &link).unwrap();

        assert_eq!(read_file(&file).unwrap(), b"Be brief.");
        assert_eq!(read_file(&link).unwrap(), b"Be brief.");
        let mut scan = Scan::default();
        assert_eq!(scan.read_text(&link).as_deref(), Some("Be brief."));
        assert!(scan.problems.is_empty());
    }

    #[test]
    fn a_device_behind_a_link_is_refused_and_recorded_as_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let link = dev_zero_link(dir.path());

        assert!(read_file(&link).is_err());
        let mut scan = Scan::default();
        assert_eq!(scan.read_text(&link), None);

        assert_eq!(
            scan.problems,
            vec![Problem::new(
                &link,
                ProblemKind::Unreadable,
                "Can't read it: it isn't a regular file"
            )]
        );
    }

    #[test]
    fn a_missing_file_is_nothing_and_no_problem() {
        let dir = tempfile::tempdir().unwrap();
        let mut scan = Scan::default();

        assert_eq!(scan.read_text(&dir.path().join("gone.md")), None);

        assert!(scan.problems.is_empty());
    }

    #[test]
    fn json_quietly_gives_nothing_for_a_device_and_the_object_for_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let link = dev_zero_link(dir.path());
        let file = dir.path().join("settings.json");
        fs::write(&file, r#"{"theme":"dark"}"#).unwrap();

        assert_eq!(json_quietly(&link), None);
        assert_eq!(
            json_quietly(&file).unwrap().get("theme"),
            Some(&Value::from("dark"))
        );
    }

    #[test]
    fn walk_descends_into_a_linked_folder_and_finds_a_linked_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        let elsewhere = dir.path().join("elsewhere");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(elsewhere.join("shared")).unwrap();
        fs::write(elsewhere.join("shared/rule.md"), "Rule").unwrap();
        fs::write(elsewhere.join("note.md"), "Note").unwrap();
        symlink(elsewhere.join("shared"), root.join("linked-folder")).unwrap();
        symlink(elsewhere.join("note.md"), root.join("linked-note.md")).unwrap();
        fs::write(root.join("plain.md"), "Plain").unwrap();

        let found = walk(&root, 2, &is_markdown);

        assert_eq!(
            found,
            [
                root.join("linked-folder/rule.md"),
                root.join("linked-note.md"),
                root.join("plain.md"),
            ]
        );
        assert_eq!(
            subfolders(&root),
            [("linked-folder".to_string(), root.join("linked-folder"))]
        );
    }
}
