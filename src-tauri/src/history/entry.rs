//! What one entry of the history holds: the applied plan's summary and environment, and per file what the change
//! did, with the hashes of the content before and after. The content before lives beside the entry (`store`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A content hash that stays the same across runs and builds (SHA-256), unlike the writer's `Fingerprint`, which
/// only lives as long as a plan: the history outlives the app.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(transparent)]
pub struct ContentHash(String);

impl ContentHash {
    pub fn of(content: &[u8]) -> Self {
        Self(format!("{:x}", Sha256::digest(content)))
    }
}

/// What a change did to a file, as `edits::writer::FileChange` names it.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    Write,
    Create,
    Delete,
    Copy,
    Rename,
    RemoveDir,
    Restore,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub kind: ChangeKind,
    /// The file the change left new, changed or removed (the target of a copy or rename).
    pub path: PathBuf,
    /// The source of a copy or rename.
    #[serde(default)]
    pub from: Option<PathBuf>,
    /// The content the change replaced, removed or moved (`Write`, `Delete`, `Rename`); its bytes are kept beside
    /// the entry. `None` for a file the change made, and when the content couldn't be read before the change.
    #[serde(default)]
    pub before: Option<ContentHash>,
    /// The content the change left at `path`; `None` when it left nothing there.
    #[serde(default)]
    pub after: Option<ContentHash>,
    /// The permission bits of the file the change removed or moved, so Revert puts it back as it was.
    #[serde(default)]
    pub mode: Option<u32>,
}

impl FileRecord {
    /// The record names `path`, as the file it changed or the one it moved or copied from.
    pub fn names(&self, path: &Path) -> bool {
        self.path == path || self.from.as_deref() == Some(path)
    }
}

/// One applied plan.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    /// When it was applied, in UTC milliseconds.
    pub time: i64,
    pub summary: String,
    /// The environment open when it was applied.
    pub profile: PathBuf,
    #[serde(default)]
    pub project: Option<PathBuf>,
    /// In the order the plan applied them.
    pub files: Vec<FileRecord>,
    /// The folders the plan made for new files; Revert removes them again once they are empty.
    #[serde(default)]
    pub made_folders: Vec<PathBuf>,
}

impl Entry {
    /// The record of the first change that names `path`.
    pub fn record_for(&self, path: &Path) -> Option<(usize, &FileRecord)> {
        self.files
            .iter()
            .enumerate()
            .find(|(_, record)| record.names(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn record(kind: ChangeKind, path: &str, from: Option<&str>) -> FileRecord {
        FileRecord {
            kind,
            path: PathBuf::from(path),
            from: from.map(PathBuf::from),
            before: None,
            after: None,
            mode: None,
        }
    }

    fn entry(files: Vec<FileRecord>) -> Entry {
        Entry {
            id: "1731852300000-0a1b2c3d".into(),
            time: 1_731_852_300_000,
            summary: "Save Release notes".into(),
            profile: PathBuf::from("/demo/.claude"),
            project: None,
            files,
            made_folders: Vec::new(),
        }
    }

    #[test]
    fn content_hashes_are_sha256_in_lowercase_hex() {
        for (content, expected) in [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
        ] {
            assert_eq!(
                serde_json::to_value(ContentHash::of(content.as_bytes())).unwrap(),
                json!(expected),
                "{content:?}"
            );
        }
    }

    #[test]
    fn different_content_hashes_differently() {
        assert_ne!(ContentHash::of(b"one"), ContentHash::of(b"two"));
        assert_eq!(ContentHash::of(b"one"), ContentHash::of(b"one"));
    }

    #[test]
    fn change_kinds_serialize_in_camel_case() {
        for (kind, expected) in [
            (ChangeKind::Write, "write"),
            (ChangeKind::Create, "create"),
            (ChangeKind::Delete, "delete"),
            (ChangeKind::Copy, "copy"),
            (ChangeKind::Rename, "rename"),
            (ChangeKind::RemoveDir, "removeDir"),
            (ChangeKind::Restore, "restore"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), json!(expected));
        }
    }

    #[test]
    fn an_entry_is_stored_with_camel_case_fields() {
        let mut entry = entry(vec![FileRecord {
            before: Some(ContentHash::of(b"abc")),
            after: Some(ContentHash::of(b"")),
            mode: Some(0o640),
            ..record(ChangeKind::Rename, "/demo/b.md", Some("/demo/a.md"))
        }]);
        entry.project = Some(PathBuf::from("/demo/app"));
        entry.made_folders = vec![PathBuf::from("/demo/new")];
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "id": "1731852300000-0a1b2c3d",
                "time": 1_731_852_300_000_i64,
                "summary": "Save Release notes",
                "profile": "/demo/.claude",
                "project": "/demo/app",
                "files": [{
                    "kind": "rename",
                    "path": "/demo/b.md",
                    "from": "/demo/a.md",
                    "before": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                    "after": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                    "mode": 0o640,
                }],
                "madeFolders": ["/demo/new"],
            })
        );
    }

    #[test]
    fn an_entry_without_the_optional_fields_still_reads() {
        let stored = json!({
            "id": "1731852300000-0a1b2c3d",
            "time": 1_731_852_300_000_i64,
            "summary": "Save Release notes",
            "profile": "/demo/.claude",
            "files": [{ "kind": "create", "path": "/demo/a.md" }],
        });
        let read: Entry = serde_json::from_value(stored).unwrap();
        assert_eq!(
            read,
            entry(vec![record(ChangeKind::Create, "/demo/a.md", None)])
        );
    }

    #[test]
    fn a_record_names_its_target_and_its_source() {
        let moved = record(ChangeKind::Rename, "/demo/b.md", Some("/demo/a.md"));
        assert!(moved.names(Path::new("/demo/b.md")));
        assert!(moved.names(Path::new("/demo/a.md")));
        assert!(!moved.names(Path::new("/demo/c.md")));
    }

    #[test]
    fn record_for_finds_the_first_change_that_names_the_path() {
        let entry = entry(vec![
            record(ChangeKind::Write, "/demo/a.md", None),
            record(ChangeKind::Copy, "/demo/b.md", Some("/demo/a.md")),
        ]);
        let (index, found) = entry.record_for(Path::new("/demo/a.md")).unwrap();
        assert_eq!((index, found.kind), (0, ChangeKind::Write));
        let (index, found) = entry.record_for(Path::new("/demo/b.md")).unwrap();
        assert_eq!((index, found.kind), (1, ChangeKind::Copy));
        assert!(entry.record_for(Path::new("/demo/c.md")).is_none());
    }
}
