//! `keybindings.json`: the owner's key per command id, `null` for a command left without one. Entries that are
//! no key or have no command are dropped on load (ADR 0013).

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::Shortcuts;

/// The file's content; parses every entry on its own, so one bad entry never costs the others.
#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
#[serde(transparent)]
pub(super) struct Keybindings(pub Shortcuts);

impl<'de> Deserialize<'de> for Keybindings {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = serde_json::Value::deserialize(deserializer)?;
        let serde_json::Value::Object(entries) = raw else {
            return Ok(Self::default());
        };
        let shortcuts = entries
            .into_iter()
            .filter_map(|(command, key)| match key {
                serde_json::Value::Null => Some((command, None)),
                serde_json::Value::String(key) => Some((command, Some(key))),
                _ => None,
            })
            .collect();
        Ok(Self(repaired(shortcuts)))
    }
}

/// Trimmed command ids and keys; entries without a command or with a blank key are dropped.
pub(super) fn repaired(shortcuts: Shortcuts) -> Shortcuts {
    shortcuts
        .into_iter()
        .filter_map(|(command, key)| {
            let command = command.trim();
            if command.is_empty() {
                return None;
            }
            let key = match key {
                None => None,
                Some(key) if key.trim().is_empty() => return None,
                Some(key) => Some(key.trim().to_string()),
            };
            Some((command.to_string(), key))
        })
        .collect::<BTreeMap<_, _>>()
}
