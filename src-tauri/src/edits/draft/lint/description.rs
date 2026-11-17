//! What Claude reads to pick an item: a description that competes with a sibling's, says little, or runs much
//! longer than the siblings'. Only for the types Claude picks by their description (skills, agents, commands).

use std::collections::HashSet;

use super::Subject;
use crate::detail::facts::{Issue, Severity};
use crate::environment::{EnvItem, ItemState};
use crate::scan::schema::schema;
use crate::scan::{ItemType, type_info};

/// The types Claude picks by their description.
const DESCRIBED_TYPES: [ItemType; 3] = [ItemType::Skill, ItemType::Agent, ItemType::Command];
/// The field these issues are about.
const FIELD: &str = "description";
/// Shorter words carry no meaning of their own for telling two descriptions apart.
const MIN_KEY_WORD_CHARS: usize = 4;
/// Words long enough to count that still say nothing about what an item does.
const STOP_WORDS: &[&str] = &[
    "that", "this", "with", "when", "what", "from", "your", "into", "them", "they", "their",
    "used", "uses", "using", "should", "would", "about", "after", "before", "only", "also", "such",
    "than", "then", "will", "have", "user", "asks", "claude",
];
/// Two descriptions sharing this share of their key words (Jaccard) compete for the same requests.
const OVERLAP_SHARE: f64 = 0.45;
/// The closest siblings named; more would bury the other issues.
const MAX_OVERLAPS: usize = 2;
/// "Longer than most" needs this many siblings with a description to mean anything.
const MIN_SIBLINGS_FOR_LENGTH: usize = 4;
/// A description this many times the siblings' median length stands out.
const LONG_FACTOR: f64 = 1.5;

pub fn issues(subject: &Subject, items: &[EnvItem]) -> Vec<Issue> {
    let description = subject.text(FIELD);
    if description.is_empty() || !DESCRIBED_TYPES.contains(&subject.item_type) {
        return Vec::new();
    }
    let siblings: Vec<&EnvItem> = items
        .iter()
        .filter(|other| {
            other.item_type == subject.item_type
                && other.id != subject.id
                && other.slug != subject.slug
                && other.state == ItemState::Active
                && !other.description.trim().is_empty()
        })
        .collect();
    let mut found = overlaps(description, &siblings);
    found.extend(vague(description));
    found.extend(longer_than_most(subject.item_type, description, &siblings));
    found
}

fn key_words(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= MIN_KEY_WORD_CHARS && !STOP_WORDS.contains(word))
        .map(str::to_string)
        .collect()
}

/// The Jaccard similarity of two key-word sets.
fn share(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let shared = a.intersection(b).count();
    let all = a.len() + b.len() - shared;
    if all == 0 {
        0.0
    } else {
        shared as f64 / all as f64
    }
}

fn overlaps(description: &str, siblings: &[&EnvItem]) -> Vec<Issue> {
    let words = key_words(description);
    let mut close: Vec<(&EnvItem, f64)> = siblings
        .iter()
        .map(|other| (*other, share(&words, &key_words(&other.description))))
        .filter(|(_, share)| *share >= OVERLAP_SHARE)
        .collect();
    close.sort_by(|a, b| b.1.total_cmp(&a.1));
    close
        .into_iter()
        .take(MAX_OVERLAPS)
        .map(|(other, share)| {
            let percent = (share * 100.0).round();
            Issue::new(
                Severity::Warning,
                Some(FIELD),
                format!(
                    "Overlaps with {} ({percent}% shared key words); Claude may pick the wrong one",
                    other.name
                ),
            )
        })
        .collect()
}

/// The first vague phrase in `description`, as a whole word (a trailing `s` allowed).
fn vague(description: &str) -> Option<Issue> {
    let lower = description.to_lowercase();
    let phrase = schema()
        .vague_phrases
        .iter()
        .find(|phrase| contains_word(&lower, phrase))?;
    Some(Issue::new(
        Severity::Hint,
        Some(FIELD),
        format!("“{phrase}” is vague; say what it does and when to use it"),
    ))
}

fn contains_word(text: &str, phrase: &str) -> bool {
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    text.match_indices(phrase).any(|(start, _)| {
        let rest = &text[start + phrase.len()..];
        let rest = rest.strip_prefix('s').unwrap_or(rest);
        !is_word(text[..start].chars().next_back()) && !is_word(rest.chars().next())
    })
}

fn longer_than_most(
    item_type: ItemType,
    description: &str,
    siblings: &[&EnvItem],
) -> Option<Issue> {
    if siblings.len() < MIN_SIBLINGS_FOR_LENGTH {
        return None;
    }
    let median = median_length(siblings);
    let length = description.chars().count();
    (length as f64 > median * LONG_FACTOR).then(|| {
        Issue::new(
            Severity::Hint,
            Some(FIELD),
            format!(
                "Longer than most of your {} ({length} characters; typical is {})",
                type_info(item_type).plural.to_lowercase(),
                median.round()
            ),
        )
    })
}

/// The median length of the siblings' descriptions, in characters; `siblings` isn't empty.
fn median_length(siblings: &[&EnvItem]) -> f64 {
    let mut lengths: Vec<usize> = siblings
        .iter()
        .map(|other| other.description.trim().chars().count())
        .collect();
    lengths.sort_unstable();
    let middle = lengths.len() / 2;
    if lengths.len() % 2 == 1 {
        lengths[middle] as f64
    } else {
        (lengths[middle - 1] + lengths[middle]) as f64 / 2.0
    }
}
