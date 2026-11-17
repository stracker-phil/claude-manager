//! The search and the every-session filter: which items and files the list and the sidebar counts keep.

use super::ListQuery;
use crate::environment::{EnvItem, ItemState};

pub struct Filter {
    /// The search's words, lowercased; a row matches when its text holds every one.
    words: Vec<String>,
    every_session_only: bool,
}

impl Filter {
    pub fn new(query: &ListQuery) -> Self {
        Self {
            words: query
                .search
                .split_whitespace()
                .map(str::to_lowercase)
                .collect(),
            every_session_only: query.every_session_only,
        }
    }

    /// Whether `texts` together hold every word of the search.
    fn matches_text(&self, texts: &[&str]) -> bool {
        let text = texts.join("\n").to_lowercase();
        self.words.iter().all(|word| text.contains(word.as_str()))
    }

    fn matches_search(&self, item: &EnvItem) -> bool {
        self.matches_text(&[
            &item.name,
            &item.slug,
            &item.description,
            &item.source_label,
        ])
    }

    pub fn item(&self, item: &EnvItem) -> bool {
        self.matches_search(item) && (!self.every_session_only || loads_every_session(item))
    }

    /// A file shows when its path or one of its items matches the search, and, with the filter on, when one of
    /// its items loads every session.
    pub fn file(&self, path_text: &str, items: &[&EnvItem]) -> bool {
        let searched =
            self.matches_text(&[path_text]) || items.iter().any(|item| self.matches_search(item));
        searched && (!self.every_session_only || items.iter().any(|item| loads_every_session(item)))
    }
}

/// The item loads and costs something in every session.
fn loads_every_session(item: &EnvItem) -> bool {
    item.state == ItemState::Active && item.cost.every_session > 0
}
