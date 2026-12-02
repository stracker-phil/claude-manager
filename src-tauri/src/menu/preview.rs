//! The Preview menu's sources: a caption, then "Include <source>" per layer of the session preview, checked while
//! it is in the preview, above Reset Preview. They sit in the menu itself, so a new set of sources builds the bar
//! again; new checks alone are set in place.

use burrow_tauri::menu::{Entry, Item};

use crate::preview::PreviewLayer;
use crate::preview::commands::INCLUDE_PREFIX;

const CAPTION: &str = "Preview a New Session With";

/// The caption and one check item per source, without keys.
pub fn source_entries(layers: &[PreviewLayer]) -> Vec<Entry> {
    let sources = layers.iter().map(|layer| {
        Item::new(
            format!("Include {}", layer.label),
            format!("{INCLUDE_PREFIX}{}", layer.key),
        )
        .checked(layer.on)
        .no_key()
        .into()
    });
    std::iter::once(Entry::placeholder(CAPTION))
        .chain(sources)
        .collect()
}
