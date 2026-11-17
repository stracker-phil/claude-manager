//! Getting around the main window: Go To's items with the ones opened last first (`go_to.rs`,
//! `recent-items.json`) and the glossary the labels explain their terms with (`glossary.rs`). The back and
//! forward history is the page's own view state (ADR 0001).

pub mod commands;
mod glossary;
mod go_to;

pub use glossary::{GLOSSARY, GlossaryEntry};
pub use go_to::{GoToItem, go_to_item, items_for};
