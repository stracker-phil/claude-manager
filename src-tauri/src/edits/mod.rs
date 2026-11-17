//! Changes to Claude Code's files: `writer` is the one write path (ADR 0007); every change is a `plan`, held by
//! id, reviewed as a diff and applied by id (ADR 0015). `target` says what a row edits, `draft` what the editor
//! holds and how it becomes the file's text, `editor` the item editor's core, `ops` New Item, New File, Duplicate,
//! Move, Rename and Convert to Skill, `commands` the Tauri commands.

pub mod commands;
pub mod draft;
pub mod editor;
pub mod ops;
pub mod plan;
pub mod target;
pub mod writer;

use std::sync::atomic::{AtomicBool, Ordering};

use plan::store::Plans;

/// The editing session the app keeps for the main window: plans waiting for review, and whether the page holds
/// unsaved changes (closing the window or opening another project asks first).
#[derive(Default)]
pub struct Editing {
    pub plans: Plans,
    unsaved: AtomicBool,
}

impl Editing {
    pub fn set_unsaved(&self, unsaved: bool) {
        self.unsaved.store(unsaved, Ordering::SeqCst);
    }

    pub fn unsaved(&self) -> bool {
        self.unsaved.load(Ordering::SeqCst)
    }
}
