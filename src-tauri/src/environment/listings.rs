//! What `claude mcp list` printed for the last few selections, and which selections it is being asked for. It
//! health-checks every server and can take seconds, so the scan never waits for it: a selection without an answer
//! shows its Connectors as pending until the background ask stores one. Reload forgets everything.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex};

use super::recent::Recent;
use super::selection::Selection;
use crate::error::AppResult;
use crate::lock::MutexExt;

/// How many selections keep their answer; switching back to one of them shows its Connectors at once.
pub const KEPT_LISTINGS: usize = 8;

/// A claim to ask `claude mcp list` for one selection; an answer to a claim made before Reload isn't kept. A claim
/// dropped unanswered (its thread didn't start or panicked) lets the selection be asked for again.
pub struct ListingClaim {
    pub selection: Selection,
    epoch: u64,
    inner: Arc<Mutex<Inner>>,
}

impl Drop for ListingClaim {
    fn drop(&mut self) {
        let mut inner = self.inner.lock_unpoisoned();
        if inner.epoch == self.epoch {
            inner.asking.remove(&self.selection);
        }
    }
}

impl PartialEq for ListingClaim {
    fn eq(&self, other: &Self) -> bool {
        self.selection == other.selection && self.epoch == other.epoch
    }
}

impl fmt::Debug for ListingClaim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListingClaim")
            .field("selection", &self.selection)
            .field("epoch", &self.epoch)
            .finish()
    }
}

#[derive(Default)]
pub struct Listings {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    kept: Recent<Selection, AppResult<String>>,
    asking: HashSet<Selection>,
    /// Counts Reloads.
    epoch: u64,
}

impl Default for Inner {
    fn default() -> Self {
        Self {
            kept: Recent::new(KEPT_LISTINGS),
            asking: HashSet::new(),
            epoch: 0,
        }
    }
}

impl Listings {
    /// The answer kept for `selection`, which becomes the most recently used.
    pub fn get(&self, selection: &Selection) -> Option<AppResult<String>> {
        self.inner.lock_unpoisoned().kept.get(selection)
    }

    /// A claim to ask for `selection`; `None` when its answer is kept or it is being asked for already.
    pub fn claim(&self, selection: &Selection) -> Option<ListingClaim> {
        let mut inner = self.inner.lock_unpoisoned();
        if inner.asking.contains(selection) || inner.kept.contains(selection) {
            return None;
        }
        inner.asking.insert(selection.clone());
        Some(ListingClaim {
            selection: selection.clone(),
            epoch: inner.epoch,
            inner: Arc::clone(&self.inner),
        })
    }

    /// Keeps the answer to `claim`, evicting the least recently used beyond `KEPT_LISTINGS`; returns false after a
    /// Reload since the claim.
    pub fn finish(&self, claim: ListingClaim, listing: AppResult<String>) -> bool {
        let mut inner = self.inner.lock_unpoisoned();
        if claim.epoch != inner.epoch {
            return false;
        }
        inner.asking.remove(&claim.selection);
        inner.kept.keep(claim.selection.clone(), listing);
        true
    }

    /// Reload: forgets every answer; answers still on their way aren't kept.
    pub fn clear(&self) {
        let mut inner = self.inner.lock_unpoisoned();
        inner.kept.clear();
        inner.asking.clear();
        inner.epoch += 1;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::error::AppError;

    fn selection(project: &str) -> Selection {
        Selection {
            profile: PathBuf::from("/w/home/.claude"),
            project: Some(PathBuf::from(format!("/w/projects/{project}"))),
        }
    }

    fn answered(listings: &Listings, selection: &Selection, text: &str) {
        let claim = listings.claim(selection).unwrap();
        assert!(listings.finish(claim, Ok(text.into())));
    }

    #[test]
    fn a_selection_can_be_claimed_once_while_its_answer_is_on_the_way() {
        let listings = Listings::default();
        let acme = selection("acme-api");

        let first = listings.claim(&acme);
        let second = listings.claim(&acme);
        let other = listings.claim(&selection("northwind-notes"));

        assert_eq!(first.map(|claim| claim.selection.clone()), Some(acme));
        assert_eq!(second, None);
        assert!(other.is_some());
    }

    #[test]
    fn a_claim_dropped_without_an_answer_lets_its_selection_be_claimed_again() {
        let listings = Listings::default();
        let acme = selection("acme-api");

        drop(listings.claim(&acme).unwrap());

        assert!(listings.claim(&acme).is_some());
        assert_eq!(listings.get(&acme), None);
    }

    #[test]
    fn a_claim_dropped_after_a_reload_leaves_the_new_claim_alone() {
        let listings = Listings::default();
        let acme = selection("acme-api");
        let stale = listings.claim(&acme).unwrap();
        listings.clear();
        let _fresh = listings.claim(&acme).unwrap();

        drop(stale);

        assert_eq!(listings.claim(&acme), None);
    }

    #[test]
    fn a_kept_answer_is_returned_and_blocks_a_new_claim() {
        let listings = Listings::default();
        let acme = selection("acme-api");

        answered(&listings, &acme, "one");

        assert_eq!(listings.get(&acme), Some(Ok("one".to_string())));
        assert_eq!(listings.claim(&acme), None);
        assert_eq!(listings.get(&selection("northwind-notes")), None);
    }

    #[test]
    fn a_failed_answer_is_kept_like_any_other() {
        let listings = Listings::default();
        let acme = selection("acme-api");
        let claim = listings.claim(&acme).unwrap();

        assert!(listings.finish(claim, Err(AppError::Io("boom".into()))));

        assert_eq!(listings.get(&acme), Some(Err(AppError::Io("boom".into()))));
    }

    #[test]
    fn clearing_forgets_the_answers_and_allows_a_new_claim() {
        let listings = Listings::default();
        let acme = selection("acme-api");
        let northwind = selection("northwind-notes");
        answered(&listings, &acme, "one");
        let _in_flight = listings.claim(&northwind).unwrap();

        listings.clear();

        assert_eq!(listings.get(&acme), None);
        assert!(listings.claim(&acme).is_some());
        assert!(listings.claim(&northwind).is_some());
    }

    #[test]
    fn an_answer_to_a_claim_made_before_clearing_is_not_kept() {
        let listings = Listings::default();
        let acme = selection("acme-api");
        let stale = listings.claim(&acme).unwrap();
        listings.clear();

        let kept = listings.finish(stale, Ok("old".into()));

        assert!(!kept);
        assert_eq!(listings.get(&acme), None);
        assert!(listings.claim(&acme).is_some());
    }

    #[test]
    fn only_the_most_recent_answers_are_kept_and_the_least_recently_used_is_dropped_first() {
        let listings = Listings::default();
        let names: Vec<String> = (0..KEPT_LISTINGS + 1).map(|n| format!("app-{n}")).collect();
        for name in &names[..KEPT_LISTINGS] {
            answered(&listings, &selection(name), name);
        }

        let before_overflow = listings.get(&selection(&names[0]));
        answered(&listings, &selection(&names[KEPT_LISTINGS]), "last");

        assert_eq!(before_overflow, Some(Ok(names[0].clone())));
        assert_eq!(listings.get(&selection(&names[1])), None);
        for name in names.iter().filter(|name| **name != names[1]) {
            assert!(listings.get(&selection(name)).is_some(), "{name}");
        }
    }

    #[test]
    fn without_a_use_in_between_the_oldest_answer_is_the_one_dropped() {
        let listings = Listings::default();
        let names: Vec<String> = (0..KEPT_LISTINGS + 1).map(|n| format!("app-{n}")).collect();
        for name in &names {
            answered(&listings, &selection(name), name);
        }

        assert_eq!(listings.get(&selection(&names[0])), None);
        assert!(listings.get(&selection(&names[1])).is_some());
    }

    #[test]
    fn answering_again_replaces_the_kept_answer() {
        let listings = Listings::default();
        let acme = selection("acme-api");
        answered(&listings, &acme, "one");
        listings.clear();

        answered(&listings, &acme, "two");

        assert_eq!(listings.get(&acme), Some(Ok("two".to_string())));
    }
}
