//! A short list of values by key, most recently used first, that forgets the least recently used beyond its
//! capacity.

use std::collections::VecDeque;

pub struct Recent<K, V> {
    capacity: usize,
    entries: VecDeque<(K, V)>,
}

impl<K: PartialEq, V: Clone> Recent<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: VecDeque::new(),
        }
    }

    /// The value for `key`, which becomes the most recently used.
    pub fn get(&mut self, key: &K) -> Option<V> {
        let index = self.entries.iter().position(|(kept, _)| kept == key)?;
        let entry = self.entries.remove(index)?;
        let value = entry.1.clone();
        self.entries.push_front(entry);
        Some(value)
    }

    pub fn contains(&self, key: &K) -> bool {
        self.entries.iter().any(|(kept, _)| kept == key)
    }

    /// Keeps `value` for `key` as the most recently used, forgetting the least recently used beyond the capacity.
    pub fn keep(&mut self, key: K, value: V) {
        self.entries.retain(|(kept, _)| *kept != key);
        self.entries.push_front((key, value));
        self.entries.truncate(self.capacity);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(capacity: usize, keys: &[&'static str]) -> Recent<&'static str, u32> {
        let mut recent = Recent::new(capacity);
        for (value, key) in keys.iter().enumerate() {
            recent.keep(*key, value as u32);
        }
        recent
    }

    #[test]
    fn the_least_recently_used_entry_is_dropped_beyond_the_capacity() {
        let mut recent = filled(2, &["a", "b"]);

        recent.keep("c", 2);

        assert_eq!(recent.get(&"a"), None);
        assert_eq!(recent.get(&"b"), Some(1));
        assert_eq!(recent.get(&"c"), Some(2));
    }

    #[test]
    fn getting_an_entry_makes_it_the_most_recently_used_so_it_survives() {
        let mut recent = filled(2, &["a", "b"]);

        assert_eq!(recent.get(&"a"), Some(0));
        recent.keep("c", 2);

        assert_eq!(recent.get(&"a"), Some(0));
        assert_eq!(recent.get(&"b"), None);
    }

    #[test]
    fn keeping_an_existing_key_replaces_its_value_without_duplicating_it() {
        let mut recent = filled(2, &["a", "b"]);

        recent.keep("a", 9);
        recent.keep("c", 2);

        assert_eq!(recent.get(&"a"), Some(9));
        assert_eq!(recent.get(&"b"), None);
        assert_eq!(recent.get(&"c"), Some(2));
    }

    #[test]
    fn asking_whether_an_entry_is_kept_does_not_count_as_a_use() {
        let mut recent = filled(2, &["a", "b"]);

        assert!(recent.contains(&"a"));
        assert!(!recent.contains(&"z"));
        recent.keep("c", 2);

        assert!(!recent.contains(&"a"));
        assert!(recent.contains(&"b"));
    }

    #[test]
    fn clearing_forgets_every_entry() {
        let mut recent = filled(2, &["a", "b"]);

        recent.clear();

        assert!(!recent.contains(&"a"));
        assert_eq!(recent.get(&"b"), None);
    }
}
