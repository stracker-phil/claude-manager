//! Where removed files go: the Mac's Trash, or a folder of the app's own, so tests and the debug build never
//! fill the owner's Trash (ADR 0047).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use objc2_foundation::{NSFileManager, NSString, NSURL};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrashBin {
    /// The Mac's Trash; Finder's Put Back restores from it.
    System,
    /// A plain folder the items are moved into.
    Folder(PathBuf),
}

impl TrashBin {
    /// The Mac's Trash, except in unit tests, which use a folder in the temp directory.
    pub fn for_build() -> Self {
        if cfg!(test) {
            Self::Folder(std::env::temp_dir().join("claude-manager-test-trash"))
        } else {
            Self::System
        }
    }

    /// Moves the file or folder at `path` into the bin.
    pub(super) fn take(&self, path: &Path) -> io::Result<()> {
        match self {
            Self::System => to_system_trash(path),
            Self::Folder(bin) => into_folder(bin, path),
        }
    }
}

fn to_system_trash(path: &Path) -> io::Result<()> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|error| io::Error::other(error.localizedDescription().to_string()))
}

/// Under its own name, or with a number when the bin holds that name already.
fn into_folder(bin: &Path, path: &Path) -> io::Result<()> {
    fs::create_dir_all(bin)?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "nothing to move"))?;
    let mut target = bin.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        target = bin.join(format!("{} {nanos}", name.to_string_lossy()));
    }
    fs::rename(path, target)
}
