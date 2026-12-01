//! The one write path into Claude Code's files (ADR 0007). Changes to one file run one at a time; each checks
//! the file still holds the content it was planned against (`Fingerprint`) and reports `conflict` otherwise;
//! content lands through a temp file and a rename; a create, copy or rename never replaces an existing file; and
//! `WritePolicy` refuses read-only places. `precheck` tells whether a change would go through without writing.

mod fingerprint;
mod folders;
mod policy;
mod trash;

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub use fingerprint::Fingerprint;
pub use policy::{WritePolicy, plain, resolved};
pub use trash::TrashBin;

use crate::error::{AppError, AppResult};
use crate::lock::{MutexExt, RwLockExt};

/// What Finder leaves in a folder: never copied along, and it doesn't keep a folder from counting as empty.
pub const FINDER_FILE: &str = ".DS_Store";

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
    /// Moves the file or folder `path` to the trash bin. Every file in it must still hold the content it was
    /// planned against, and a folder must hold no file the plan doesn't name (Finder's `.DS_Store` aside).
    Trash {
        path: PathBuf,
        files: Vec<(PathBuf, Fingerprint)>,
    },
    /// Moves a file (creating the target's folders); refused when the target exists.
    Rename {
        from: PathBuf,
        to: PathBuf,
        expected: Fingerprint,
    },
    /// A new file `to` with the bytes and permissions of `from` (and its folders); refused when `to` exists.
    /// `from` is only read, so it may lie in a read-only place.
    Copy {
        from: PathBuf,
        to: PathBuf,
        expected: Fingerprint,
    },
    /// Removes the folder when nothing but Finder's `.DS_Store` is left in it; a folder that still holds
    /// something, or is gone, stays as it is.
    RemoveDir { path: PathBuf },
    /// Puts a removed file back: creates `to` (and its folders) with the bytes of `from` and the permissions
    /// `mode`; refused when `to` exists. `from` is only read.
    Restore {
        from: PathBuf,
        to: PathBuf,
        expected: Fingerprint,
        mode: u32,
    },
}

impl FileChange {
    /// Every path the change touches, in the order it names them.
    fn paths(&self) -> Vec<&Path> {
        match self {
            FileChange::Create { path, .. }
            | FileChange::Write { path, .. }
            | FileChange::Delete { path, .. }
            | FileChange::Trash { path, .. }
            | FileChange::RemoveDir { path } => vec![path],
            FileChange::Rename { from, to, .. }
            | FileChange::Copy { from, to, .. }
            | FileChange::Restore { from, to, .. } => vec![from, to],
        }
    }

    /// The paths the change writes, which the policy must allow.
    pub fn written(&self) -> Vec<&Path> {
        match self {
            FileChange::Copy { to, .. } | FileChange::Restore { to, .. } => vec![to],
            other => other.paths(),
        }
    }

    /// The file or folder the change leaves new or changed (the target of a copy or rename).
    pub fn path(&self) -> &Path {
        match self {
            FileChange::Create { path, .. }
            | FileChange::Write { path, .. }
            | FileChange::Delete { path, .. }
            | FileChange::Trash { path, .. }
            | FileChange::RemoveDir { path } => path,
            FileChange::Rename { to, .. }
            | FileChange::Copy { to, .. }
            | FileChange::Restore { to, .. } => to,
        }
    }

    /// The folders the change makes on the way to its new file, nearest the root last; none when it makes no file.
    pub(crate) fn missing_folders(&self) -> Vec<PathBuf> {
        let path = match self {
            FileChange::Create { path, .. } => path,
            FileChange::Copy { to, .. }
            | FileChange::Rename { to, .. }
            | FileChange::Restore { to, .. } => to,
            FileChange::Write { .. }
            | FileChange::Delete { .. }
            | FileChange::Trash { .. }
            | FileChange::RemoveDir { .. } => {
                return Vec::new();
            }
        };
        path.ancestors()
            .skip(1)
            .take_while(|dir| fs::symlink_metadata(dir).is_err())
            .map(Path::to_path_buf)
            .collect()
    }
}

pub struct FileWriter {
    policy: RwLock<WritePolicy>,
    gates: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    trash: TrashBin,
}

impl FileWriter {
    /// A writer that trashes into `TrashBin::for_build`.
    pub fn new(policy: WritePolicy) -> Self {
        Self::with_trash(policy, TrashBin::for_build())
    }

    pub fn with_trash(policy: WritePolicy, trash: TrashBin) -> Self {
        Self {
            policy: RwLock::new(policy),
            gates: Mutex::default(),
            trash,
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

    /// Whether `change` would go through now: the policy allows its paths, the files it starts from hold the
    /// planned content, and the files it creates don't exist yet. Nothing is written.
    pub fn precheck(&self, change: &FileChange) -> AppResult<()> {
        self.check_policy(change)?;
        match change {
            FileChange::Create { path, .. } => absent(path),
            FileChange::Write { path, expected, .. } => {
                let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
                ensure_unchanged(&target, expected).map(drop)
            }
            FileChange::Delete { path, expected } => ensure_unchanged(path, expected).map(drop),
            FileChange::Trash { path, files } => ensure_trashable(path, files),
            FileChange::Rename { from, to, expected }
            | FileChange::Copy { from, to, expected }
            | FileChange::Restore {
                from, to, expected, ..
            } => {
                ensure_unchanged(from, expected)?;
                absent(to)
            }
            FileChange::RemoveDir { .. } => Ok(()),
        }
    }

    fn check_policy(&self, change: &FileChange) -> AppResult<()> {
        let policy = self.policy.read_unpoisoned();
        for path in change.written() {
            policy.check(path)?;
        }
        // A copy or restore only reads its source, but never through `..` or a relative path.
        change.paths().into_iter().try_for_each(policy::plain)
    }

    pub fn apply(&self, change: &FileChange) -> AppResult<()> {
        self.check_policy(change)?;
        let mut paths = change.paths();
        // Always taken in the same order, so two renames between the same files can't wait on each other.
        paths.sort();
        paths.dedup();
        let gates: Vec<_> = paths.iter().map(|path| self.gate(path)).collect();
        let _turns: Vec<_> = gates.iter().map(|gate| gate.lock_unpoisoned()).collect();
        match change {
            FileChange::Create { path, content } => create_with(path, content.as_bytes(), None),
            FileChange::Write {
                path,
                expected,
                content,
            } => write(path, expected, content),
            FileChange::Delete { path, expected } => delete(path, expected),
            FileChange::Trash { path, files } => {
                ensure_trashable(path, files)?;
                self.trash.take(path).map_err(io_error(path))
            }
            FileChange::Rename { from, to, expected } => rename(from, to, expected),
            FileChange::Copy { from, to, expected } => folders::copy(from, to, expected, None),
            FileChange::Restore {
                from,
                to,
                expected,
                mode,
            } => folders::copy(from, to, expected, Some(*mode)),
            FileChange::RemoveDir { path } => folders::remove_empty_dir(path),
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

/// Nothing is at `path`, not even a dangling symlink.
fn absent(path: &Path) -> AppResult<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(already_exists(path)),
        Err(_) => Ok(()),
    }
}

/// A new file at `path` with `content` and, when given, the permissions `mode`; its folders are made as needed.
/// The content lands in a temp file first and is then linked in place, so an existing file is never replaced.
fn create_with(path: &Path, content: &[u8], mode: Option<u32>) -> AppResult<()> {
    absent(path)?;
    let dir = path.parent().unwrap_or(Path::new("/"));
    fs::create_dir_all(dir).map_err(io_error(dir))?;
    let tmp = temp_path(path);
    let landed = write_new(&tmp, content, mode).and_then(|()| fs::hard_link(&tmp, path));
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
    if let Err(e) = write_new(&tmp, content.as_bytes(), Some(mode)) {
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

/// Every file named still holds its planned content, and a folder holds no file besides them.
fn ensure_trashable(path: &Path, files: &[(PathBuf, Fingerprint)]) -> AppResult<()> {
    for (file, expected) in files {
        ensure_unchanged(file, expected)?;
    }
    let meta = fs::symlink_metadata(path).map_err(io_error(path))?;
    if !meta.is_dir() {
        return Ok(());
    }
    let mut found = Vec::new();
    folders::files_in(path, &mut found).map_err(io_error(path))?;
    if let Some(added) = found
        .iter()
        .find(|path| !files.iter().any(|(file, _)| file == *path))
    {
        return Err(AppError::Conflict(format!(
            "{} was added since the change was planned",
            name_of(added)
        )));
    }
    Ok(())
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
fn write_new(path: &Path, content: &[u8], mode: Option<u32>) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Some(mode) = mode {
        file.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    file.write_all(content)?;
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

    fn copy_change(from: &Path, to: &Path, expected: &str) -> FileChange {
        FileChange::Copy {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            expected: fp(expected),
        }
    }

    fn remove_dir(path: &Path) -> FileChange {
        FileChange::RemoveDir {
            path: path.to_path_buf(),
        }
    }

    fn mode_of(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn copy_makes_a_new_file_with_the_bytes_of_the_source_and_keeps_the_source() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let to = dir.path().join("b.md");
        fs::write(&from, "body\n").unwrap();

        writer().apply(&copy_change(&from, &to, "body\n")).unwrap();

        assert_eq!(fs::read_to_string(&to).unwrap(), "body\n");
        assert_eq!(fs::read_to_string(&from).unwrap(), "body\n");
        assert_eq!(names_in(dir.path()), ["a.md", "b.md"]);
    }

    #[test]
    fn copy_keeps_the_mode_of_the_source() {
        let dir = temp_config_dir();
        for mode in [0o600, 0o644, 0o755] {
            let from = dir.path().join(format!("from-{mode:o}"));
            let to = dir.path().join(format!("to-{mode:o}"));
            fs::write(&from, "x").unwrap();
            fs::set_permissions(&from, fs::Permissions::from_mode(mode)).unwrap();

            writer().apply(&copy_change(&from, &to, "x")).unwrap();

            assert_eq!(mode_of(&to), mode, "{mode:o}");
        }
    }

    #[test]
    fn copy_keeps_bytes_that_are_not_text() {
        let dir = temp_config_dir();
        let from = dir.path().join("icon.bin");
        let to = dir.path().join("icon-copy.bin");
        let bytes = [0u8, 159, 146, 150, 255, 10, 0];
        fs::write(&from, bytes).unwrap();
        let expected = Fingerprint::of(&bytes);

        writer()
            .apply(&FileChange::Copy {
                from: from.clone(),
                to: to.clone(),
                expected,
            })
            .unwrap();

        assert_eq!(fs::read(&to).unwrap(), bytes);
    }

    #[test]
    fn copy_makes_the_folders_of_the_target_and_leaves_no_temp_file_behind() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let to = dir.path().join("x/y/b.md");
        fs::write(&from, "body").unwrap();

        writer().apply(&copy_change(&from, &to, "body")).unwrap();

        assert_eq!(names_in(&dir.path().join("x/y")), ["b.md"]);
        assert_eq!(names_in(dir.path()), ["a.md", "x"]);
    }

    #[test]
    fn copy_never_overwrites_an_existing_target() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let to = dir.path().join("b.md");
        fs::write(&from, "source").unwrap();
        fs::write(&to, "mine").unwrap();

        let result = writer().apply(&copy_change(&from, &to, "source"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(fs::read_to_string(&to).unwrap(), "mine");
        assert_eq!(names_in(dir.path()), ["a.md", "b.md"]);
    }

    #[test]
    fn copy_refuses_a_target_that_is_a_dangling_symlink() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let link = dir.path().join("link.md");
        let missing = dir.path().join("missing.md");
        fs::write(&from, "source").unwrap();
        symlink(&missing, &link).unwrap();

        let result = writer().apply(&copy_change(&from, &link, "source"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert!(!missing.exists());
    }

    #[test]
    fn copy_conflicts_when_the_source_changed_and_creates_nothing() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let to = dir.path().join("sub/b.md");
        fs::write(&from, "edited elsewhere").unwrap();

        let result = writer().apply(&copy_change(&from, &to, "planned against"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert_eq!(names_in(dir.path()), ["a.md"]);
    }

    #[test]
    fn copy_conflicts_when_the_source_was_deleted() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        let to = dir.path().join("b.md");

        let result = writer().apply(&copy_change(&from, &to, "body"));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert!(names_in(dir.path()).is_empty());
    }

    #[test]
    fn copy_may_read_from_a_read_only_place_but_not_write_into_one() {
        let dir = temp_config_dir();
        let managed = dir.path().join("plugins");
        fs::create_dir_all(&managed).unwrap();
        let inside = managed.join("skill.md");
        let outside = dir.path().join("copy.md");
        fs::write(&inside, "body").unwrap();
        let writer = FileWriter::new(WritePolicy::new(vec![managed.clone()]));

        writer
            .apply(&copy_change(&inside, &outside, "body"))
            .unwrap();
        let refused = writer.apply(&copy_change(&outside, &managed.join("copy.md"), "body"));

        assert_eq!(fs::read_to_string(&outside).unwrap(), "body");
        assert_eq!(kind(refused), ErrorKind::ReadOnly);
        assert_eq!(names_in(&managed), ["skill.md"]);
    }

    #[test]
    fn copy_refuses_a_source_that_is_relative_or_goes_through_parent_folders() {
        let dir = temp_config_dir();
        let to = dir.path().join("b.md");
        fs::write(dir.path().join("a.md"), "body").unwrap();
        let escaping = dir.path().join("sub/../a.md");

        for from in [PathBuf::from("a.md"), escaping] {
            let result = writer().apply(&copy_change(&from, &to, "body"));
            assert_eq!(kind(result), ErrorKind::Invalid, "{}", from.display());
        }
        assert_eq!(names_in(dir.path()), ["a.md"]);
    }

    #[test]
    fn copy_is_refused_for_every_target_while_the_real_files_are_read_only() {
        let dir = temp_config_dir();
        let from = dir.path().join("a.md");
        fs::write(&from, "body").unwrap();
        let writer = FileWriter::new(WritePolicy::refuse_all());

        let result = writer.apply(&copy_change(&from, &dir.path().join("b.md"), "body"));

        assert_eq!(kind(result), ErrorKind::ReadOnly);
        assert_eq!(names_in(dir.path()), ["a.md"]);
    }

    #[test]
    fn remove_dir_removes_an_empty_folder() {
        let dir = temp_config_dir();
        let folder = dir.path().join("skills/old");
        fs::create_dir_all(&folder).unwrap();

        writer().apply(&remove_dir(&folder)).unwrap();

        assert!(!folder.exists());
        assert_eq!(names_in(&dir.path().join("skills")), Vec::<String>::new());
    }

    #[test]
    fn remove_dir_removes_a_folder_that_only_holds_the_finder_file() {
        let dir = temp_config_dir();
        let folder = dir.path().join("old");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(".DS_Store"), [0u8, 1]).unwrap();

        writer().apply(&remove_dir(&folder)).unwrap();

        assert!(!folder.exists());
    }

    #[test]
    fn remove_dir_leaves_a_folder_that_still_holds_something() {
        let dir = temp_config_dir();
        let folder = dir.path().join("old");
        fs::create_dir_all(folder.join("nested")).unwrap();
        fs::write(folder.join(".DS_Store"), "").unwrap();
        fs::write(folder.join("keep.md"), "mine").unwrap();

        writer().apply(&remove_dir(&folder)).unwrap();

        assert_eq!(names_in(&folder), [".DS_Store", "keep.md", "nested"]);
        assert_eq!(fs::read_to_string(folder.join("keep.md")).unwrap(), "mine");
    }

    #[test]
    fn remove_dir_leaves_a_folder_that_only_holds_an_empty_subfolder() {
        let dir = temp_config_dir();
        let folder = dir.path().join("old");
        fs::create_dir_all(folder.join("nested")).unwrap();

        writer().apply(&remove_dir(&folder)).unwrap();

        assert_eq!(names_in(&folder), ["nested"]);
    }

    #[test]
    fn remove_dir_keeps_the_finder_file_of_a_folder_that_stays() {
        let dir = temp_config_dir();
        let folder = dir.path().join("old");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(".DS_Store"), "").unwrap();
        fs::write(folder.join("keep.md"), "mine").unwrap();

        writer().apply(&remove_dir(&folder)).unwrap();

        assert!(folder.join(".DS_Store").exists());
    }

    #[test]
    fn remove_dir_of_a_missing_folder_does_nothing() {
        let dir = temp_config_dir();

        writer()
            .apply(&remove_dir(&dir.path().join("gone")))
            .unwrap();

        assert!(names_in(dir.path()).is_empty());
    }

    #[test]
    fn remove_dir_never_removes_a_file() {
        let dir = temp_config_dir();
        let file = dir.path().join("note.md");
        fs::write(&file, "mine").unwrap();

        writer().apply(&remove_dir(&file)).unwrap();

        assert_eq!(fs::read_to_string(&file).unwrap(), "mine");
    }

    #[test]
    fn remove_dir_never_removes_a_link_to_a_folder_or_the_folder_it_links_to() {
        let dir = temp_config_dir();
        let real = dir.path().join("real");
        let link = dir.path().join("link");
        fs::create_dir_all(&real).unwrap();
        symlink(&real, &link).unwrap();

        writer().apply(&remove_dir(&link)).unwrap();

        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert!(real.is_dir());
    }

    #[test]
    fn remove_dir_is_refused_inside_a_read_only_place_and_for_unplain_paths() {
        let dir = temp_config_dir();
        let managed = dir.path().join("plugins");
        let folder = managed.join("old");
        fs::create_dir_all(&folder).unwrap();
        let guarded = FileWriter::new(WritePolicy::new(vec![managed]));

        assert_eq!(
            kind(guarded.apply(&remove_dir(&folder))),
            ErrorKind::ReadOnly
        );
        assert!(folder.is_dir());
        for path in [PathBuf::from("old"), dir.path().join("a/../old")] {
            assert_eq!(
                kind(writer().apply(&remove_dir(&path))),
                ErrorKind::Invalid,
                "{}",
                path.display()
            );
        }
    }

    #[test]
    fn precheck_accepts_changes_that_would_go_through_and_writes_nothing() {
        let dir = temp_config_dir();
        let existing = dir.path().join("existing.md");
        let folder = dir.path().join("empty");
        fs::write(&existing, "old").unwrap();
        fs::create_dir_all(&folder).unwrap();
        let link_target = dir.path().join("store.md");
        let link = dir.path().join("link.md");
        fs::write(&link_target, "linked").unwrap();
        symlink(&link_target, &link).unwrap();
        let before = names_in(dir.path());

        for change in [
            create(&dir.path().join("new/deep.md"), "x"),
            write_change(&existing, "old", "new"),
            write_change(&link, "linked", "new"),
            FileChange::Delete {
                path: existing.clone(),
                expected: fp("old"),
            },
            rename_change(&existing, &dir.path().join("moved/new.md"), "old"),
            copy_change(&existing, &dir.path().join("copy/new.md"), "old"),
            remove_dir(&folder),
        ] {
            writer().precheck(&change).unwrap();
        }

        assert_eq!(names_in(dir.path()), before);
        assert_eq!(fs::read_to_string(&existing).unwrap(), "old");
        assert_eq!(fs::read_to_string(&link_target).unwrap(), "linked");
        assert!(folder.is_dir());
    }

    #[test]
    fn precheck_conflicts_for_a_taken_target_a_stale_source_or_a_missing_source() {
        let dir = temp_config_dir();
        let existing = dir.path().join("existing.md");
        let taken = dir.path().join("taken.md");
        let missing = dir.path().join("missing.md");
        fs::write(&existing, "current").unwrap();
        fs::write(&taken, "mine").unwrap();
        let dangling = dir.path().join("dangling.md");
        symlink(&missing, &dangling).unwrap();

        let cases = [
            ("create over a file", create(&taken, "x")),
            ("create over a dangling link", create(&dangling, "x")),
            (
                "write against old content",
                write_change(&existing, "stale", "x"),
            ),
            ("write to a missing file", write_change(&missing, "a", "x")),
            (
                "delete against old content",
                FileChange::Delete {
                    path: existing.clone(),
                    expected: fp("stale"),
                },
            ),
            (
                "delete of a missing file",
                FileChange::Delete {
                    path: missing.clone(),
                    expected: fp("a"),
                },
            ),
            (
                "rename onto a file",
                rename_change(&existing, &taken, "current"),
            ),
            (
                "rename of a stale source",
                rename_change(&existing, &dir.path().join("free.md"), "stale"),
            ),
            (
                "copy onto a file",
                copy_change(&existing, &taken, "current"),
            ),
            (
                "copy onto a dangling link",
                copy_change(&existing, &dangling, "current"),
            ),
            (
                "copy of a stale source",
                copy_change(&existing, &dir.path().join("free.md"), "stale"),
            ),
            (
                "copy of a missing source",
                copy_change(&missing, &dir.path().join("free.md"), "a"),
            ),
        ];

        for (name, change) in cases {
            let result = writer().precheck(&change);
            assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict, "{name}");
        }
        assert_eq!(fs::read_to_string(&existing).unwrap(), "current");
        assert_eq!(fs::read_to_string(&taken).unwrap(), "mine");
    }

    #[test]
    fn precheck_applies_the_policy_to_what_a_change_writes_and_to_every_path_it_names() {
        let dir = temp_config_dir();
        let managed = dir.path().join("plugins");
        fs::create_dir_all(&managed).unwrap();
        let inside = managed.join("a.md");
        let outside = dir.path().join("b.md");
        fs::write(&inside, "body").unwrap();
        fs::write(&outside, "body").unwrap();
        let writer = FileWriter::new(WritePolicy::new(vec![managed.clone()]));

        writer
            .precheck(&copy_change(&inside, &dir.path().join("c.md"), "body"))
            .unwrap();
        for (name, change, expected) in [
            (
                "copy into",
                copy_change(&outside, &managed.join("c.md"), "body"),
                ErrorKind::ReadOnly,
            ),
            (
                "rename out of",
                rename_change(&inside, &dir.path().join("c.md"), "body"),
                ErrorKind::ReadOnly,
            ),
            (
                "create in",
                create(&managed.join("new.md"), "x"),
                ErrorKind::ReadOnly,
            ),
            (
                "copy from a relative path",
                copy_change(Path::new("a.md"), &dir.path().join("c.md"), "body"),
                ErrorKind::Invalid,
            ),
        ] {
            assert_eq!(
                writer.precheck(&change).unwrap_err().kind(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn a_change_names_what_it_writes_and_what_it_leaves_new_or_changed() {
        let (a, b) = (PathBuf::from("/w/a.md"), PathBuf::from("/w/b.md"));

        let copy = copy_change(&a, &b, "x");
        let rename = rename_change(&a, &b, "x");
        let created = create(&a, "x");
        let write = write_change(&a, "x", "y");
        let folder = remove_dir(&a);

        assert_eq!(copy.written(), [b.as_path()]);
        assert_eq!(rename.written(), [a.as_path(), b.as_path()]);
        assert_eq!(created.written(), [a.as_path()]);
        assert_eq!(write.written(), [a.as_path()]);
        assert_eq!(folder.written(), [a.as_path()]);
        assert_eq!(copy.path(), b);
        assert_eq!(rename.path(), b);
        assert_eq!(created.path(), a);
        assert_eq!(write.path(), a);
        assert_eq!(folder.path(), a);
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

    fn restore_change(from: &Path, to: &Path, expected: &str, mode: u32) -> FileChange {
        FileChange::Restore {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
            expected: fp(expected),
            mode,
        }
    }

    #[test]
    fn restore_makes_a_new_file_with_the_bytes_of_the_source_and_keeps_the_source() {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        let to = dir.path().join("skills/deploy/run.sh");
        fs::write(&from, "echo deploy\n").unwrap();

        writer()
            .apply(&restore_change(&from, &to, "echo deploy\n", 0o755))
            .unwrap();

        assert_eq!(fs::read_to_string(&to).unwrap(), "echo deploy\n");
        assert_eq!(fs::read_to_string(&from).unwrap(), "echo deploy\n");
        assert_eq!(names_in(&dir.path().join("skills/deploy")), ["run.sh"]);
        assert_eq!(names_in(dir.path()), ["kept.before", "skills"]);
    }

    #[test]
    fn restore_gives_the_file_the_given_mode_whatever_the_mode_of_the_source() {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        fs::write(&from, "x").unwrap();
        fs::set_permissions(&from, fs::Permissions::from_mode(0o600)).unwrap();

        for (mode, expected) in [
            (0o600, 0o600),
            (0o644, 0o644),
            (0o755, 0o755),
            (0o4755, 0o755),
        ] {
            let to = dir.path().join(format!("to-{mode:o}"));

            writer()
                .apply(&restore_change(&from, &to, "x", mode))
                .unwrap();

            assert_eq!(mode_of(&to), expected, "{mode:o}");
        }
    }

    #[test]
    fn restore_keeps_bytes_that_are_not_text() {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        let to = dir.path().join("logo.bin");
        let bytes = [0u8, 159, 146, 150, 255, 10, 0];
        fs::write(&from, bytes).unwrap();

        writer()
            .apply(&FileChange::Restore {
                from: from.clone(),
                to: to.clone(),
                expected: Fingerprint::of(&bytes),
                mode: 0o644,
            })
            .unwrap();

        assert_eq!(fs::read(&to).unwrap(), bytes);
    }

    #[test]
    fn restore_never_overwrites_an_existing_target_or_a_dangling_link() {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        let taken = dir.path().join("taken.md");
        let link = dir.path().join("link.md");
        let missing = dir.path().join("missing.md");
        fs::write(&from, "source").unwrap();
        fs::write(&taken, "mine").unwrap();
        symlink(&missing, &link).unwrap();

        for target in [&taken, &link] {
            let result = writer().apply(&restore_change(&from, target, "source", 0o644));
            assert_eq!(kind(result), ErrorKind::Conflict, "{}", target.display());
        }

        assert_eq!(fs::read_to_string(&taken).unwrap(), "mine");
        assert!(!missing.exists());
    }

    #[test]
    fn restore_conflicts_when_the_source_changed_or_is_gone_and_creates_nothing() {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        let to = dir.path().join("sub/back.md");
        fs::write(&from, "edited").unwrap();

        let changed = writer().apply(&restore_change(&from, &to, "planned against", 0o644));
        fs::remove_file(&from).unwrap();
        let gone = writer().apply(&restore_change(&from, &to, "planned against", 0o644));

        assert_eq!(kind(changed), ErrorKind::Conflict);
        assert_eq!(kind(gone), ErrorKind::Conflict);
        assert!(names_in(dir.path()).is_empty());
    }

    #[test]
    fn restore_checks_the_policy_only_for_its_target_and_still_refuses_unplain_paths() {
        let dir = temp_config_dir();
        let managed = dir.path().join("plugins");
        fs::create_dir_all(&managed).unwrap();
        let inside = managed.join("kept.before");
        let outside = dir.path().join("back.md");
        fs::write(&inside, "body").unwrap();
        let writer = FileWriter::new(WritePolicy::new(vec![managed.clone()]));

        writer
            .apply(&restore_change(&inside, &outside, "body", 0o644))
            .unwrap();
        let into = writer.apply(&restore_change(
            &outside,
            &managed.join("back.md"),
            "body",
            0o644,
        ));
        let relative = writer.apply(&restore_change(
            Path::new("kept.before"),
            &dir.path().join("other.md"),
            "body",
            0o644,
        ));

        assert_eq!(fs::read_to_string(&outside).unwrap(), "body");
        assert_eq!(kind(into), ErrorKind::ReadOnly);
        assert_eq!(kind(relative), ErrorKind::Invalid);
        assert_eq!(names_in(&managed), ["kept.before"]);
    }

    #[test]
    fn precheck_of_a_restore_accepts_a_free_target_and_conflicts_for_a_taken_one_or_a_stale_source()
    {
        let dir = temp_config_dir();
        let from = dir.path().join("kept.before");
        let taken = dir.path().join("taken.md");
        fs::write(&from, "body").unwrap();
        fs::write(&taken, "mine").unwrap();
        let free = dir.path().join("deep/free.md");

        writer()
            .precheck(&restore_change(&from, &free, "body", 0o644))
            .unwrap();

        for (name, change) in [
            ("taken target", restore_change(&from, &taken, "body", 0o644)),
            ("stale source", restore_change(&from, &free, "stale", 0o644)),
        ] {
            let result = writer().precheck(&change);
            assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict, "{name}");
        }
        assert_eq!(names_in(dir.path()), ["kept.before", "taken.md"]);
    }

    #[test]
    fn a_restore_writes_only_its_target_and_leaves_that_file_new() {
        let (from, to) = (PathBuf::from("/w/kept.before"), PathBuf::from("/w/back.md"));

        let restore = restore_change(&from, &to, "x", 0o644);

        assert_eq!(restore.written(), [to.as_path()]);
        assert_eq!(restore.path(), to);
    }

    fn bin_writer(bin: &Path) -> FileWriter {
        FileWriter::with_trash(
            WritePolicy::new(Vec::new()),
            TrashBin::Folder(bin.to_path_buf()),
        )
    }

    fn trash_change(path: &Path, files: &[(&Path, &str)]) -> FileChange {
        FileChange::Trash {
            path: path.to_path_buf(),
            files: files
                .iter()
                .map(|(file, content)| (file.to_path_buf(), fp(content)))
                .collect(),
        }
    }

    fn skill_folder(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let folder = root.join("skills/release-notes");
        let skill = folder.join("SKILL.md");
        let script = folder.join("scripts/collect.sh");
        fs::create_dir_all(script.parent().unwrap()).unwrap();
        fs::write(&skill, "Write release notes.\n").unwrap();
        fs::write(&script, "echo notes\n").unwrap();
        (folder, skill, script)
    }

    #[test]
    fn trashing_a_file_moves_it_into_the_bin_with_its_bytes() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let path = dir.path().join("note.md");
        fs::write(&path, "body").unwrap();

        bin_writer(&bin)
            .apply(&trash_change(&path, &[(&path, "body")]))
            .unwrap();

        assert!(!path.exists());
        assert_eq!(names_in(&bin), ["note.md"]);
        assert_eq!(fs::read_to_string(bin.join("note.md")).unwrap(), "body");
    }

    #[test]
    fn trashing_a_folder_moves_the_whole_folder_as_one_item() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let (folder, skill, script) = skill_folder(dir.path());

        bin_writer(&bin)
            .apply(&trash_change(
                &folder,
                &[
                    (&skill, "Write release notes.\n"),
                    (&script, "echo notes\n"),
                ],
            ))
            .unwrap();

        assert!(!folder.exists());
        assert_eq!(names_in(&bin), ["release-notes"]);
        assert_eq!(
            fs::read_to_string(bin.join("release-notes/SKILL.md")).unwrap(),
            "Write release notes.\n"
        );
        assert_eq!(
            fs::read_to_string(bin.join("release-notes/scripts/collect.sh")).unwrap(),
            "echo notes\n"
        );
    }

    #[test]
    fn trashing_a_second_item_with_the_same_name_keeps_both_in_the_bin() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let writer = bin_writer(&bin);
        let first = dir.path().join("one/note.md");
        let second = dir.path().join("two/note.md");
        fs::create_dir_all(first.parent().unwrap()).unwrap();
        fs::create_dir_all(second.parent().unwrap()).unwrap();
        fs::write(&first, "first").unwrap();
        fs::write(&second, "second").unwrap();

        writer
            .apply(&trash_change(&first, &[(&first, "first")]))
            .unwrap();
        writer
            .apply(&trash_change(&second, &[(&second, "second")]))
            .unwrap();

        let mut contents: Vec<String> = names_in(&bin)
            .iter()
            .map(|name| fs::read_to_string(bin.join(name)).unwrap())
            .collect();
        contents.sort();
        assert_eq!(contents, ["first", "second"]);
        assert!(!first.exists());
        assert!(!second.exists());
    }

    #[test]
    fn trashing_a_file_that_changed_since_planning_conflicts_and_moves_nothing() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let (folder, skill, script) = skill_folder(dir.path());
        let change = trash_change(
            &folder,
            &[(&skill, "planned against"), (&script, "echo notes\n")],
        );
        let writer = bin_writer(&bin);

        let prechecked = writer.precheck(&change);
        let applied = writer.apply(&change);

        assert_eq!(kind(prechecked), ErrorKind::Conflict);
        assert_eq!(kind(applied), ErrorKind::Conflict);
        assert_eq!(
            fs::read_to_string(&skill).unwrap(),
            "Write release notes.\n"
        );
        assert!(script.exists());
        assert!(!bin.exists());
    }

    #[test]
    fn trashing_a_file_that_was_deleted_since_planning_conflicts() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let path = dir.path().join("note.md");

        let result = bin_writer(&bin).apply(&trash_change(&path, &[(&path, "body")]));

        assert_eq!(kind(result), ErrorKind::Conflict);
        assert!(!bin.exists());
    }

    #[test]
    fn trashing_a_folder_that_got_a_new_file_since_planning_conflicts_and_moves_nothing() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let (folder, skill, script) = skill_folder(dir.path());
        let change = trash_change(
            &folder,
            &[
                (&skill, "Write release notes.\n"),
                (&script, "echo notes\n"),
            ],
        );
        fs::write(folder.join("scripts/added.sh"), "echo added\n").unwrap();
        let writer = bin_writer(&bin);

        let prechecked = writer.precheck(&change);
        let applied = writer.apply(&change);

        assert_eq!(kind(prechecked), ErrorKind::Conflict);
        assert_eq!(kind(applied), ErrorKind::Conflict);
        assert!(folder.join("scripts/added.sh").exists());
        assert!(skill.exists());
        assert!(!bin.exists());
    }

    #[test]
    fn a_finder_file_in_a_trashed_folder_does_not_block_the_move() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let (folder, skill, script) = skill_folder(dir.path());
        fs::write(folder.join(FINDER_FILE), [0u8, 1]).unwrap();
        fs::write(folder.join("scripts").join(FINDER_FILE), [0u8, 1]).unwrap();
        let change = trash_change(
            &folder,
            &[
                (&skill, "Write release notes.\n"),
                (&script, "echo notes\n"),
            ],
        );
        let writer = bin_writer(&bin);

        writer.precheck(&change).unwrap();
        writer.apply(&change).unwrap();

        assert!(!folder.exists());
        assert_eq!(names_in(&bin), ["release-notes"]);
    }

    #[test]
    fn trashing_inside_a_read_only_place_is_refused_and_moves_nothing() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let managed = dir.path().join("plugins");
        let path = managed.join("note.md");
        fs::create_dir_all(&managed).unwrap();
        fs::write(&path, "body").unwrap();
        let writer = FileWriter::with_trash(
            WritePolicy::new(vec![managed]),
            TrashBin::Folder(bin.clone()),
        );
        let change = trash_change(&path, &[(&path, "body")]);

        let prechecked = writer.precheck(&change);
        let applied = writer.apply(&change);

        assert_eq!(kind(prechecked), ErrorKind::ReadOnly);
        assert_eq!(kind(applied), ErrorKind::ReadOnly);
        assert_eq!(fs::read_to_string(&path).unwrap(), "body");
        assert!(!bin.exists());
    }

    #[test]
    fn precheck_of_a_trash_that_would_go_through_moves_nothing() {
        let dir = temp_config_dir();
        let bin = dir.path().join("bin");
        let (folder, skill, script) = skill_folder(dir.path());

        bin_writer(&bin)
            .precheck(&trash_change(
                &folder,
                &[
                    (&skill, "Write release notes.\n"),
                    (&script, "echo notes\n"),
                ],
            ))
            .unwrap();

        assert!(skill.exists());
        assert!(script.exists());
        assert!(!bin.exists());
    }

    #[test]
    fn a_trash_names_the_item_it_removes_as_what_it_writes() {
        let path = PathBuf::from("/w/skills/release-notes");
        let file = PathBuf::from("/w/skills/release-notes/SKILL.md");

        let trash = trash_change(&path, &[(&file, "x")]);

        assert_eq!(trash.written(), [path.as_path()]);
        assert_eq!(trash.path(), path);
    }
}
