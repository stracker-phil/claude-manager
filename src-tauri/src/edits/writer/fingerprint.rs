//! What a plan remembers of a file's content, to tell at apply time whether the file changed since.

use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::io;
use std::path::Path;

/// The content's length and hash. `DefaultHasher::new()` is the same in every run of one build; plans never
/// outlive the app (ADR 0015), so a fingerprint is never compared across builds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fingerprint(String);

impl std::fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl Fingerprint {
    pub fn of(content: &[u8]) -> Self {
        let mut hasher = DefaultHasher::new();
        hasher.write(content);
        Self(format!("{}-{:016x}", content.len(), hasher.finish()))
    }

    /// The fingerprint of the file at `path`; `None` when there is no file.
    pub fn of_file(path: &Path) -> io::Result<Option<Self>> {
        match fs::read(path) {
            Ok(content) => Ok(Some(Self::of(&content))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}
