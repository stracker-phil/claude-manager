//! The history on disk (ADR 0012: files, no database): one private folder per entry in `<config dir>/history/`,
//! named `<UTC milliseconds>-<8 hex digits>`, holding `entry.json` and `<index>.before` (the content file
//! `<index>` held before the change). An entry is written into a `.tmp-<id>` folder and renamed into place, so it
//! is either complete or missing. Pruning keeps at most `MAX_ENTRIES`, none older than `MAX_AGE`.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use chrono::{DateTime, Utc};

use super::entry::{ContentHash, Entry};
use super::snapshot::Snapshot;
use crate::error::{AppError, AppResult};
use crate::lock::MutexExt;
use crate::store::create_private_dir;

/// The history's folder in the config dir.
pub const HISTORY_DIR: &str = "history";
/// Entries kept at most; recording another drops the oldest.
pub const MAX_ENTRIES: usize = 200;
/// How long an entry is kept.
pub const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);

const ENTRY_FILE: &str = "entry.json";
const TEMP_PREFIX: &str = ".tmp-";

pub struct History {
    dir: PathBuf,
    /// Recording, pruning and clearing take turns.
    turn: Mutex<()>,
}

impl History {
    /// The history in `config_dir`; nothing is read or made until it is used.
    pub fn open(config_dir: &Path) -> Self {
        Self {
            dir: config_dir.join(HISTORY_DIR),
            turn: Mutex::new(()),
        }
    }

    /// Keeps what `snapshot` read before a plan was applied as a new entry, then prunes. Returns the new entry.
    pub fn record(
        &self,
        snapshot: Snapshot,
        summary: &str,
        profile: &Path,
        project: Option<&Path>,
        now: DateTime<Utc>,
    ) -> AppResult<Entry> {
        let time = now.timestamp_millis();
        let id = format!(
            "{time:013}-{}",
            &uuid::Uuid::new_v4().simple().to_string()[..8]
        );
        let entry = Entry {
            id: id.clone(),
            time,
            summary: summary.to_string(),
            profile: profile.to_path_buf(),
            project: project.map(Path::to_path_buf),
            files: snapshot
                .files
                .iter()
                .map(|file| file.record.clone())
                .collect(),
            made_folders: snapshot.made_folders,
        };
        {
            let _turn = self.turn.lock_unpoisoned();
            create_private_dir(&self.dir)?;
            let temp = self.dir.join(format!("{TEMP_PREFIX}{id}"));
            let written = write_entry(&temp, &entry, &snapshot.files)
                .and_then(|()| fs::rename(&temp, self.dir.join(&id)).map_err(AppError::from));
            if written.is_err() {
                let _ = fs::remove_dir_all(&temp);
            }
            written?;
        }
        if let Err(e) = self.prune(now) {
            log::warn!("Pruning the history failed: {e}");
        }
        Ok(entry)
    }

    /// Every readable entry, newest first; a damaged one is left out (and logged).
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self
            .entry_names()
            .into_iter()
            .filter_map(|name| match self.read_entry(&name) {
                Ok(entry) => Some(entry),
                Err(e) => {
                    log::warn!("Skipping the history entry {name}: {e}");
                    None
                }
            })
            .collect();
        entries.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.id.cmp(&a.id)));
        entries
    }

    /// The entry `id`; `not_found` once it was pruned or cleared.
    pub fn entry(&self, id: &str) -> AppResult<Entry> {
        if !is_entry_name(id) || !self.dir.join(id).is_dir() {
            return Err(gone());
        }
        self.read_entry(id)
    }

    /// Where the content file `index` of `entry` held before the change is kept.
    pub fn before_path(&self, entry: &Entry, index: usize) -> PathBuf {
        self.dir.join(&entry.id).join(format!("{index}.before"))
    }

    /// The content file `index` of `entry` held before the change, checked against its hash.
    pub fn before(&self, entry: &Entry, index: usize) -> AppResult<Vec<u8>> {
        let record = entry.files.get(index).ok_or_else(gone)?;
        let Some(hash) = &record.before else {
            return Err(AppError::NotFound(
                "Its content before this change wasn't kept".into(),
            ));
        };
        let bytes = fs::read(self.before_path(entry, index)).map_err(|_| damaged())?;
        if ContentHash::of(&bytes) != *hash {
            return Err(damaged());
        }
        Ok(bytes)
    }

    /// Drops entries older than `MAX_AGE` and all but the newest `MAX_ENTRIES`, and folders left half written.
    /// Returns how many entries it dropped. Folders it doesn't recognize stay.
    pub fn prune(&self, now: DateTime<Utc>) -> AppResult<usize> {
        let _turn = self.turn.lock_unpoisoned();
        self.remove_temp_folders();
        let oldest = now.timestamp_millis() - MAX_AGE.as_millis() as i64;
        let mut names = self.entry_names();
        // Names start with the time, so they sort oldest first.
        names.sort();
        let surplus = names.len().saturating_sub(MAX_ENTRIES);
        let dropped: Vec<&String> = names
            .iter()
            .enumerate()
            .filter(|(at, name)| *at < surplus || name_time(name).is_some_and(|t| t < oldest))
            .map(|(_, name)| name)
            .collect();
        for name in &dropped {
            fs::remove_dir_all(self.dir.join(name))?;
        }
        Ok(dropped.len())
    }

    /// Drops every entry.
    pub fn clear(&self) -> AppResult<()> {
        let _turn = self.turn.lock_unpoisoned();
        self.remove_temp_folders();
        for name in self.entry_names() {
            fs::remove_dir_all(self.dir.join(name))?;
        }
        Ok(())
    }

    fn entry_names(&self) -> Vec<String> {
        let Ok(read) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        read.filter_map(Result::ok)
            .filter(|item| item.path().is_dir())
            .filter_map(|item| item.file_name().into_string().ok())
            .filter(|name| is_entry_name(name))
            .collect()
    }

    fn remove_temp_folders(&self) {
        let Ok(read) = fs::read_dir(&self.dir) else {
            return;
        };
        for item in read.filter_map(Result::ok) {
            let name = item.file_name();
            let temp = name
                .to_str()
                .and_then(|name| name.strip_prefix(TEMP_PREFIX))
                .is_some_and(is_entry_name);
            if temp && let Err(e) = fs::remove_dir_all(item.path()) {
                log::warn!("Couldn't remove {}: {e}", item.path().display());
            }
        }
    }

    fn read_entry(&self, id: &str) -> AppResult<Entry> {
        let bytes = fs::read(self.dir.join(id).join(ENTRY_FILE)).map_err(|_| damaged())?;
        serde_json::from_slice(&bytes).map_err(|_| damaged())
    }
}

/// `<13 digits>-<8 hex digits>`.
fn is_entry_name(name: &str) -> bool {
    let Some((time, tag)) = name.split_once('-') else {
        return false;
    };
    time.len() == 13
        && time.bytes().all(|b| b.is_ascii_digit())
        && tag.len() == 8
        && tag.bytes().all(|b| b.is_ascii_hexdigit())
}

fn name_time(name: &str) -> Option<i64> {
    name.split_once('-')?.0.parse().ok()
}

fn gone() -> AppError {
    AppError::NotFound("This change is no longer in the history".into())
}

fn damaged() -> AppError {
    AppError::Io("This change's history can't be read".into())
}

/// The entry and its content files in the private folder `dir`, each synced.
fn write_entry(dir: &Path, entry: &Entry, files: &[super::snapshot::Captured]) -> AppResult<()> {
    create_private_dir(dir)?;
    for (index, file) in files.iter().enumerate() {
        if let Some(bytes) = &file.before {
            write_synced(&dir.join(format!("{index}.before")), bytes)?;
        }
    }
    let json = serde_json::to_vec_pretty(entry)?;
    write_synced(&dir.join(ENTRY_FILE), &json)?;
    Ok(())
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::entry::{ChangeKind, FileRecord};
    use crate::history::snapshot::Captured;
    use crate::test_support::temp_config_dir;
    use std::os::unix::fs::PermissionsExt;

    const BASE: i64 = 1_731_852_300_000;
    const DAY_MS: i64 = 24 * 60 * 60 * 1000;

    fn at(millis: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(millis).unwrap()
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn write_capture(path: &str, before: &str, after: &str) -> Captured {
        Captured {
            record: FileRecord {
                kind: ChangeKind::Write,
                path: PathBuf::from(path),
                from: None,
                before: Some(ContentHash::of(before.as_bytes())),
                after: Some(ContentHash::of(after.as_bytes())),
                mode: None,
            },
            before: Some(before.as_bytes().to_vec()),
        }
    }

    fn create_capture(path: &str) -> Captured {
        Captured {
            record: FileRecord {
                kind: ChangeKind::Create,
                path: PathBuf::from(path),
                from: None,
                before: None,
                after: Some(ContentHash::of(b"new")),
                mode: None,
            },
            before: None,
        }
    }

    fn snapshot(files: Vec<Captured>) -> Snapshot {
        Snapshot {
            files,
            made_folders: Vec::new(),
        }
    }

    fn record_write(history: &History, summary: &str, now: i64) -> Entry {
        history
            .record(
                snapshot(vec![write_capture("/demo/a.md", "old", "new")]),
                summary,
                Path::new("/demo/.claude"),
                None,
                at(now),
            )
            .unwrap()
    }

    fn folder_names(root: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(root.join(HISTORY_DIR))
            .unwrap()
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn make_entry_folder(root: &Path, millis: i64, tag: u32) -> String {
        let name = format!("{millis:013}-{tag:08x}");
        fs::create_dir_all(root.join(HISTORY_DIR).join(&name)).unwrap();
        name
    }

    #[test]
    fn a_recorded_entry_is_read_back_whole_with_its_content() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = history
            .record(
                Snapshot {
                    files: vec![
                        write_capture("/demo/a.md", "old a", "new a"),
                        create_capture("/demo/new/b.md"),
                        write_capture("/demo/c.md", "old c", "new c"),
                    ],
                    made_folders: vec![PathBuf::from("/demo/new")],
                },
                "Save Release notes",
                Path::new("/demo/.claude"),
                Some(Path::new("/demo/app")),
                at(BASE),
            )
            .unwrap();

        assert_eq!(entry.time, BASE);
        assert_eq!(entry.summary, "Save Release notes");
        assert_eq!(entry.profile, PathBuf::from("/demo/.claude"));
        assert_eq!(entry.project, Some(PathBuf::from("/demo/app")));
        assert_eq!(entry.made_folders, vec![PathBuf::from("/demo/new")]);
        assert_eq!(entry.files.len(), 3);
        assert_eq!(history.entry(&entry.id).unwrap(), entry);
        assert_eq!(history.entries(), vec![entry.clone()]);
        assert_eq!(history.before(&entry, 0).unwrap(), b"old a");
        assert_eq!(history.before(&entry, 2).unwrap(), b"old c");
        assert!(matches!(
            history.before(&entry, 1),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn an_entry_folder_is_named_by_the_time_and_eight_hex_digits() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = record_write(&history, "Save a", BASE);
        let (time, tag) = entry.id.split_once('-').unwrap();
        assert_eq!(time, "1731852300000");
        assert_eq!(tag.len(), 8);
        assert!(tag.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(folder_names(root.path()), vec![entry.id.clone()]);
        let folder = root.path().join(HISTORY_DIR).join(&entry.id);
        let mut files: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(files, vec!["0.before", "entry.json"]);
    }

    #[test]
    fn two_entries_in_the_same_millisecond_get_different_ids() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let first = record_write(&history, "Save a", BASE);
        let second = record_write(&history, "Save b", BASE);
        assert_ne!(first.id, second.id);
        assert_eq!(history.entries().len(), 2);
    }

    #[test]
    fn entries_come_newest_first() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let middle = record_write(&history, "middle", BASE + 1000);
        let newest = record_write(&history, "newest", BASE + 2000);
        let oldest = record_write(&history, "oldest", BASE);
        let ids: Vec<String> = history.entries().into_iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![newest.id, middle.id, oldest.id]);
    }

    #[test]
    fn a_history_that_was_never_written_is_empty() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        assert_eq!(history.entries(), Vec::new());
        assert_eq!(history.prune(at(BASE)).unwrap(), 0);
        history.clear().unwrap();
    }

    #[test]
    fn folders_and_files_are_private() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = record_write(&history, "Save a", BASE);
        let dir = root.path().join(HISTORY_DIR);
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&dir.join(&entry.id)), 0o700);
        assert_eq!(mode(&dir.join(&entry.id).join("entry.json")), 0o600);
        assert_eq!(mode(&dir.join(&entry.id).join("0.before")), 0o600);
    }

    #[test]
    fn a_history_folder_that_cannot_be_made_fails_the_recording() {
        let root = temp_config_dir();
        fs::write(root.path().join(HISTORY_DIR), "in the way").unwrap();
        let history = History::open(root.path());
        let result = history.record(
            snapshot(vec![write_capture("/demo/a.md", "old", "new")]),
            "Save a",
            Path::new("/demo/.claude"),
            None,
            at(BASE),
        );
        assert!(matches!(result, Err(AppError::Io(_))), "{result:?}");
        assert_eq!(history.entries(), Vec::new());
    }

    #[test]
    fn an_id_that_is_not_an_entry_name_is_not_found() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        record_write(&history, "Save a", BASE);
        for id in [
            "../../etc",
            "..",
            "",
            "entry.json",
            "1731852300000-zzzzzzzz",
            "1731852300000-0a1b2c3d4",
            "173185230000-0a1b2c3d",
            "1731852300000-0a1b2c3d",
        ] {
            assert!(
                matches!(history.entry(id), Err(AppError::NotFound(_))),
                "{id:?}"
            );
        }
    }

    #[test]
    fn a_damaged_entry_is_skipped_in_the_list_and_unreadable_by_id() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let good = record_write(&history, "Save a", BASE);
        let broken = record_write(&history, "Save b", BASE + 1000);
        fs::write(
            root.path()
                .join(HISTORY_DIR)
                .join(&broken.id)
                .join("entry.json"),
            "{ not json",
        )
        .unwrap();
        assert_eq!(history.entries(), vec![good]);
        assert!(matches!(history.entry(&broken.id), Err(AppError::Io(_))));
    }

    #[test]
    fn kept_content_that_was_changed_on_disk_is_refused() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = record_write(&history, "Save a", BASE);
        fs::write(history.before_path(&entry, 0), "tampered").unwrap();
        assert!(matches!(history.before(&entry, 0), Err(AppError::Io(_))));
        fs::remove_file(history.before_path(&entry, 0)).unwrap();
        assert!(matches!(history.before(&entry, 0), Err(AppError::Io(_))));
    }

    #[test]
    fn content_of_a_file_index_the_entry_does_not_have_is_not_found() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = record_write(&history, "Save a", BASE);
        assert!(matches!(
            history.before(&entry, 5),
            Err(AppError::NotFound(_))
        ));
    }

    #[test]
    fn entries_older_than_thirty_days_are_dropped() {
        for (age_ms, dropped) in [(30 * DAY_MS, 0), (30 * DAY_MS + 1, 1)] {
            let root = temp_config_dir();
            let history = History::open(root.path());
            record_write(&history, "Save a", BASE);
            assert_eq!(
                history.prune(at(BASE + age_ms)).unwrap(),
                dropped,
                "{age_ms}"
            );
            assert_eq!(history.entries().len(), 1 - dropped, "{age_ms}");
        }
    }

    #[test]
    fn recording_drops_entries_that_have_grown_too_old() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let old = record_write(&history, "old", BASE);
        let fresh = record_write(&history, "fresh", BASE + 31 * DAY_MS);
        let ids: Vec<String> = history.entries().into_iter().map(|e| e.id).collect();
        assert_eq!(ids, vec![fresh.id]);
        assert!(history.entry(&old.id).is_err());
    }

    #[test]
    fn only_the_newest_two_hundred_entries_are_kept() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let names: Vec<String> = (0..203)
            .map(|i| make_entry_folder(root.path(), BASE + i, i as u32))
            .collect();
        assert_eq!(history.prune(at(BASE + 1000)).unwrap(), 3);
        assert_eq!(folder_names(root.path()), names[3..].to_vec());
    }

    #[test]
    fn recording_into_a_full_history_drops_the_oldest() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let names: Vec<String> = (0..MAX_ENTRIES as i64)
            .map(|i| make_entry_folder(root.path(), BASE + i, i as u32))
            .collect();
        let entry = record_write(&history, "newest", BASE + 1000);
        let kept = folder_names(root.path());
        assert_eq!(kept.len(), MAX_ENTRIES);
        assert!(!kept.contains(&names[0]));
        assert!(kept.contains(&names[1]));
        assert!(kept.contains(&entry.id));
    }

    #[test]
    fn pruning_removes_half_written_folders_and_leaves_unknown_ones() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        let entry = record_write(&history, "Save a", BASE);
        let dir = root.path().join(HISTORY_DIR);
        fs::create_dir(dir.join(".tmp-1731852300000-0a1b2c3d")).unwrap();
        fs::create_dir(dir.join("notes")).unwrap();
        fs::create_dir(dir.join(".tmp-something")).unwrap();
        fs::write(dir.join("1731852300001-0a1b2c3d"), "a file").unwrap();

        assert_eq!(history.prune(at(BASE)).unwrap(), 0);

        assert_eq!(
            folder_names(root.path()),
            vec![
                ".tmp-something".to_string(),
                entry.id,
                "1731852300001-0a1b2c3d".to_string(),
                "notes".to_string()
            ]
        );
    }

    #[test]
    fn clearing_drops_every_entry_and_half_written_folder_but_not_unknown_folders() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        record_write(&history, "Save a", BASE);
        record_write(&history, "Save b", BASE + 1000);
        let dir = root.path().join(HISTORY_DIR);
        fs::create_dir(dir.join(".tmp-1731852300000-0a1b2c3d")).unwrap();
        fs::create_dir(dir.join("notes")).unwrap();

        history.clear().unwrap();

        assert_eq!(history.entries(), Vec::new());
        assert_eq!(folder_names(root.path()), vec!["notes".to_string()]);
    }

    #[test]
    fn the_history_records_again_after_it_was_cleared() {
        let root = temp_config_dir();
        let history = History::open(root.path());
        record_write(&history, "Save a", BASE);
        history.clear().unwrap();
        let entry = record_write(&history, "Save b", BASE + 1000);
        assert_eq!(history.entries(), vec![entry]);
    }
}
