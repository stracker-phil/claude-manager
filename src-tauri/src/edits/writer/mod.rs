//! The one write path into Claude Code's files (ADR 0007). Changes to one file run one at a time; each checks
//! the file still holds the content it was planned against (`Fingerprint`) and reports `conflict` otherwise;
//! content lands through a temp file and a rename; a create or a rename never replaces an existing file; and
//! `WritePolicy` refuses read-only places.

mod fingerprint;
mod policy;

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub use fingerprint::Fingerprint;
pub use policy::WritePolicy;

use crate::error::{AppError, AppResult};
use crate::lock::{MutexExt, RwLockExt};

/// One change to one file, with the content it was planned against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChange {
    /// A new file (and its folders); refused when the file exists.
    Create { path: PathBuf, content: String },
    /// New content for an existing file, keeping its permissions; a symlink keeps pointing at its target.
    Write {
        path: PathBuf,
        expected: Fingerprint,
        content: String,
    },
    Delete {
        path: PathBuf,
        expected: Fingerprint,
    },
    /// Moves a file (creating the target's folders); refused when the target exists.
    Rename {
        from: PathBuf,
        to: PathBuf,
        expected: Fingerprint,
    },
}

impl FileChange {
    fn paths(&self) -> Vec<&Path> {
        match self {
            FileChange::Create { path, .. }
            | FileChange::Write { path, .. }
            | FileChange::Delete { path, .. } => vec![path],
            FileChange::Rename { from, to, .. } => vec![from, to],
        }
    }
}

pub struct FileWriter {
    policy: RwLock<WritePolicy>,
    gates: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
}

impl FileWriter {
    pub fn new(policy: WritePolicy) -> Self {
        Self {
            policy: RwLock::new(policy),
            gates: Mutex::default(),
        }
    }

    /// Replaces the places the writer refuses.
    pub fn set_policy(&self, policy: WritePolicy) {
        *self.policy.write_unpoisoned() = policy;
    }

    /// Whether the policy lets the writer write `path`; `read_only` or `invalid` when it doesn't.
    pub fn check(&self, path: &Path) -> AppResult<()> {
        self.policy.read_unpoisoned().check(path)
    }

    pub fn apply(&self, change: &FileChange) -> AppResult<()> {
        let mut paths = change.paths();
        {
            let policy = self.policy.read_unpoisoned();
            for path in &paths {
                policy.check(path)?;
            }
        }
        // Always taken in the same order, so two renames between the same files can't wait on each other.
        paths.sort();
        paths.dedup();
        let gates: Vec<_> = paths.iter().map(|path| self.gate(path)).collect();
        let _turns: Vec<_> = gates.iter().map(|gate| gate.lock_unpoisoned()).collect();
        match change {
            FileChange::Create { path, content } => create(path, content),
            FileChange::Write {
                path,
                expected,
                content,
            } => write(path, expected, content),
            FileChange::Delete { path, expected } => delete(path, expected),
            FileChange::Rename { from, to, expected } => rename(from, to, expected),
        }
    }

    fn gate(&self, path: &Path) -> Arc<Mutex<()>> {
        Arc::clone(
            self.gates
                .lock_unpoisoned()
                .entry(path.to_path_buf())
                .or_default(),
        )
    }
}

fn io_error(path: &Path) -> impl Fn(io::Error) -> AppError + '_ {
    move |e| AppError::Io(format!("{}: {e}", path.display()))
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// The file's content matches `expected`; a missing or changed file is a conflict.
fn ensure_unchanged(path: &Path, expected: &Fingerprint) -> AppResult<fs::Metadata> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(AppError::Conflict(format!(
                "{} was deleted since the change was planned",
                name_of(path)
            )));
        }
        Err(e) => return Err(io_error(path)(e)),
    };
    let content = fs::read(path).map_err(io_error(path))?;
    if Fingerprint::of(&content) != *expected {
        return Err(AppError::Conflict(format!(
            "{} changed since the change was planned",
            name_of(path)
        )));
    }
    Ok(meta)
}

fn already_exists(path: &Path) -> AppError {
    AppError::Conflict(format!("{} already exists", name_of(path)))
}

fn create(path: &Path, content: &str) -> AppResult<()> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(already_exists(path));
    }
    let dir = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    let tmp = temp_path(path);
    let landed = write_new(&tmp, content, None).and_then(|()| fs::hard_link(&tmp, path));
    let _ = fs::remove_file(&tmp);
    match landed {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(already_exists(path)),
        Err(e) => Err(io_error(path)(e)),
    }
}

fn write(path: &Path, expected: &Fingerprint, content: &str) -> AppResult<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let meta = ensure_unchanged(&target, expected)?;
    let tmp = temp_path(&target);
    let mode = meta.permissions().mode() & 0o7777;
    if let Err(e) = write_new(&tmp, content, Some(mode)) {
        let _ = fs::remove_file(&tmp);
        return Err(io_error(&target)(e));
    }
    let now = fs::metadata(&target).map_err(io_error(&target))?;
    if now.modified().ok() != meta.modified().ok() || now.len() != meta.len() {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::Conflict(format!(
            "{} changed while it was being saved",
            name_of(path)
        )));
    }
    fs::rename(&tmp, &target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        io_error(&target)(e)
    })
}

fn delete(path: &Path, expected: &Fingerprint) -> AppResult<()> {
    ensure_unchanged(path, expected)?;
    fs::remove_file(path).map_err(io_error(path))
}

fn rename(from: &Path, to: &Path, expected: &Fingerprint) -> AppResult<()> {
    ensure_unchanged(from, expected)?;
    if fs::symlink_metadata(to).is_ok() {
        return Err(already_exists(to));
    }
    let dir = to.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    // A hard link fails when the target exists, so a file that appeared meanwhile is never replaced.
    match fs::hard_link(from, to) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(already_exists(to)),
        Err(e) => return Err(io_error(to)(e)),
    }
    fs::remove_file(from).map_err(io_error(from))
}

/// Writes and syncs a file that must not exist yet; `mode` sets its permissions.
fn write_new(path: &Path, content: &str, mode: Option<u32>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Some(mode) = mode {
        file.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    file.write_all(content.as_bytes())?;
    file.sync_all()
}

/// A hidden sibling, unique per process and moment.
fn temp_path(path: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let name = format!(".{}.{}.{nanos}.tmp", name_of(path), std::process::id());
    path.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;

    fn writer() -> FileWriter {
        FileWriter::new(WritePolicy::new(Vec::new()))
    }

    fn fp(text: &str) -> Fingerprint {
        Fingerprint::of(text.as_bytes())
    }

    fn create(path: &Path, content: &str) -> FileChange {
        FileChange::Create {
            path: path.to_path_buf(),
            content: content.into(),
        }
    }

    fn write_change(path: &Path, expected: &str, content: &str) -> FileChange {
        FileChange::Write {
            path: path.to_path_buf(),
            expected: fp(expected),
            content: content.into(),
        }
    }

    fn rename_change(from: &Path, to: &Path, expected: &str) -> FileChange {
        FileChange::Rename {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            expected: fp(expected),
        }
    }

    fn kind(result: AppResult<()>) -> ErrorKind {
        result.unwrap_err().kind()
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn create_makes_the_file_and_its_folders() {
        let dir = temp_config_dir();
        let path = dir.path().join("a/b/new.md");

        writer().apply(&create(&path, "hello")).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "hello");
        assert_eq!(names_in(&dir.path().join("a/b")), ["new.md"]);
    }

    #[test]
    fn create_never_overwrites_an_existing_file() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "mine").unwrap();

        let result = writer().apply(&create(&path, "theirs"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(names_in(dir.path()), ["note.md"]);
    }

    #[test]
    fn create_refuses_a_symlink_even_when_it_dangles() {
        let dir = temp_config_dir();
        let link = dir.path().join("link.md");
        let target = dir.path().join("missing.md");
        symlink(&target, &link).unwrap();

        let result = writer().apply(&create(&link, "x"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert!(!target.exists());
    }

    #[test]
    fn write_replaces_the_content_when_the_fingerprint_matches() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old").unwrap();

        writer().apply(&write_change(&path, "old", "new")).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(names_in(dir.path()), ["note.md"]);
    }

    #[test]
    fn write_keeps_the_file_mode() {
        let dir = temp_config_dir();
        for mode in [0o600, 0o644, 0o755] {
            let path = dir.path().join(format!("file-{mode:o}"));
            fs::write(&path, "old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();

            writer().apply(&write_change(&path, "old", "new")).unwrap();

            let actual = fs::metadata(&path).unwrap().permissions().mode() & 0o7777;
            assert_eq!(actual, mode, "{mode:o}");
        }
    }

    #[test]
    fn write_through_a_symlink_changes_the_target_and_keeps_the_link() {
        let dir = temp_config_dir();
        let target = dir.path().join("store/real.md");
        let link = dir.path().join("link.md");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "old").unwrap();
        symlink(&target, &link).unwrap();

        writer().apply(&write_change(&link, "old", "new")).unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_link(&link).unwrap(), target);
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(names_in(&dir.path().join("store")), ["real.md"]);
    }

    #[test]
    fn write_conflicts_when_the_content_changed_and_leaves_the_file_and_folder_alone() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "edited elsewhere").unwrap();

        let result = writer().apply(&write_change(&path, "planned against", "new"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&path).unwrap(), "edited elsewhere");
        assert_eq!(names_in(dir.path()), ["note.md"]);
    }

    #[test]
    fn write_conflicts_when_the_file_was_deleted() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");

        let result = writer().apply(&write_change(&path, "old", "new"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert!(names_in(dir.path()).is_empty());
    }

    #[test]
    fn delete_removes_the_file_when_the_fingerprint_matches() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "old").unwrap();

        writer()
            .apply(&FileChange::Delete {
                path: path.clone(),
                expected: fp("old"),
            })
            .unwrap();

        assert!(!path.exists());
    }

    #[test]
    fn delete_conflicts_on_a_stale_fingerprint_and_keeps_the_file() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "changed").unwrap();

        let result = writer().apply(&FileChange::Delete {
            path: path.clone(),
            expected: fp("old"),
        });

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&path).unwrap(), "changed");
    }

    #[test]
    fn rename_moves_the_file_and_creates_the_target_folders() {
        let dir = temp_config_dir();
        let from = dir.path().join("old.md");
        let to = dir.path().join("x/y/new.md");
        fs::write(&from, "body").unwrap();

        writer().apply(&rename_change(&from, &to, "body")).unwrap();

        assert!(!from.exists());
        assert_eq!(fs::read_to_string(&to).unwrap(), "body");
    }

    #[test]
    fn rename_conflicts_on_a_stale_fingerprint_and_moves_nothing() {
        let dir = temp_config_dir();
        let from = dir.path().join("old.md");
        let to = dir.path().join("new.md");
        fs::write(&from, "changed").unwrap();

        let result = writer().apply(&rename_change(&from, &to, "planned against"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(names_in(dir.path()), ["old.md"]);
    }

    #[test]
    fn rename_refuses_an_existing_target_and_keeps_both_files() {
        let dir = temp_config_dir();
        let from = dir.path().join("old.md");
        let to = dir.path().join("new.md");
        fs::write(&from, "source").unwrap();
        fs::write(&to, "target").unwrap();

        let result = writer().apply(&rename_change(&from, &to, "source"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&from).unwrap(), "source");
        assert_eq!(fs::read_to_string(&to).unwrap(), "target");
    }

    #[test]
    fn relative_and_parent_paths_are_invalid_and_nothing_is_written() {
        let dir = temp_config_dir();
        let escaping = dir.path().join("a/../escaped.md");

        for path in [PathBuf::from("relative.md"), escaping] {
            let result = writer().apply(&create(&path, "x"));
            assert_eq!(kind(result), ErrorKind::Invalid, "{}", path.display());
        }
        assert!(names_in(dir.path()).is_empty());
    }

    #[test]
    fn a_rename_into_a_read_only_place_is_refused_and_keeps_the_source() {
        let dir = temp_config_dir();
        let managed = dir.path().join("managed");
        let from = dir.path().join("old.md");
        fs::write(&from, "body").unwrap();
        let writer = FileWriter::new(WritePolicy::new(vec![managed.clone()]));

        let result = writer.apply(&rename_change(&from, &managed.join("new.md"), "body"));

        assert_eq!(kind(result), ErrorKind::ReadOnly);
        assert_eq!(names_in(dir.path()), ["old.md"]);
    }

    #[test]
    fn a_policy_that_refuses_everything_writes_nothing() {
        let dir = temp_config_dir();
        let path = dir.path().join("new.md");
        let writer = FileWriter::new(WritePolicy::refuse_all());

        assert_eq!(kind(writer.apply(&create(&path, "x"))), ErrorKind::ReadOnly);
        assert!(!path.exists());
    }

    #[test]
    fn a_new_policy_takes_effect_on_the_next_change() {
        let dir = temp_config_dir();
        let writer = writer();
        writer
            .apply(&create(&dir.path().join("one.md"), "1"))
            .unwrap();

        writer.set_policy(WritePolicy::refuse_all());
        let refused = writer.apply(&create(&dir.path().join("two.md"), "2"));
        assert_eq!(kind(refused), ErrorKind::ReadOnly);

        writer.set_policy(WritePolicy::new(Vec::new()));
        writer
            .apply(&create(&dir.path().join("three.md"), "3"))
            .unwrap();
        assert_eq!(names_in(dir.path()), ["one.md", "three.md"]);
    }

    #[test]
    fn of_two_writes_planned_against_the_same_content_exactly_one_lands() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");
        fs::write(&path, "start").unwrap();
        let writer = writer();
        let first = "a".repeat(200_000);
        let second = "b".repeat(200_000);

        let results: Vec<AppResult<()>> = std::thread::scope(|scope| {
            let handles = [&first, &second].map(|content| {
                let (writer, path) = (&writer, &path);
                scope.spawn(move || writer.apply(&write_change(path, "start", content)))
            });
            handles.map(|handle| handle.join().unwrap()).into()
        });

        let landed = results.iter().filter(|r| r.is_ok()).count();
        assert_eq!(landed, 1, "{results:?}");
        let conflicts = results
            .iter()
            .filter(|r| matches!(r, Err(AppError::Conflict(_))))
            .count();
        assert_eq!(conflicts, 1, "{results:?}");
        let content = fs::read_to_string(&path).unwrap();
        assert!(content == first || content == second);
        assert_eq!(names_in(dir.path()), ["note.md"]);
    }

    #[test]
    fn concurrent_appends_that_retry_on_conflict_all_land_without_a_torn_file() {
        let dir = temp_config_dir();
        let path = dir.path().join("log.md");
        fs::write(&path, "").unwrap();
        let writer = writer();
        let workers = 8;

        std::thread::scope(|scope| {
            for worker in 0..workers {
                let (writer, path) = (&writer, &path);
                scope.spawn(move || {
                    let line = format!("{}\n", format!("worker {worker} ").repeat(2_000));
                    loop {
                        let current = fs::read_to_string(path).unwrap();
                        let next = format!("{current}{line}");
                        match writer.apply(&write_change(path, &current, &next)) {
                            Ok(()) => break,
                            Err(AppError::Conflict(_)) => continue,
                            Err(e) => panic!("{e}"),
                        }
                    }
                });
            }
        });

        let content = fs::read_to_string(&path).unwrap();
        let mut lines: Vec<&str> = content.lines().collect();
        lines.sort();
        let expected: Vec<String> = (0..workers)
            .map(|worker| format!("worker {worker} ").repeat(2_000))
            .collect();
        assert_eq!(lines, expected);
        assert_eq!(names_in(dir.path()), ["log.md"]);
    }

    #[test]
    fn fingerprints_follow_the_content() {
        assert_eq!(fp("same"), fp("same"));
        assert_ne!(fp("one"), fp("two"));
        assert_ne!(fp(""), fp(" "));
    }

    #[test]
    fn the_fingerprint_of_a_file_is_that_of_its_content_and_none_when_missing() {
        let dir = temp_config_dir();
        let path = dir.path().join("note.md");

        assert_eq!(Fingerprint::of_file(&path).unwrap(), None);

        fs::write(&path, "body").unwrap();
        assert_eq!(Fingerprint::of_file(&path).unwrap(), Some(fp("body")));
    }
}
