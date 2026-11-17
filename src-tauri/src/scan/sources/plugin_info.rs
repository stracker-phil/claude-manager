//! A plugin's facts beside its items: manifest, marketplace, install and the settings that switch it.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::claude_paths::Profile;
use crate::scan::files::json_quietly;

/// An installed plugin that applies to the target, switched on or not.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginInfo {
    /// `name@marketplace`.
    pub id: String,
    /// The manifest's `name`, else the id's first part.
    pub name: String,
    pub root: PathBuf,
    pub enabled: bool,
    /// The manifest's version, else the install's.
    pub version: Option<String>,
    pub description: Option<String>,
    /// The id's second part.
    pub marketplace: String,
    /// Where the marketplace comes from: `github.com/example/tools`, a URL or a folder.
    pub marketplace_source: Option<String>,
    /// How it was installed: `user`, `project`, `local`.
    pub scope: Option<String>,
    /// The settings files that name it in `enabledPlugins`, in rising precedence; the last one decides.
    pub switches: Vec<PluginSwitch>,
}

/// A settings file that turns a plugin on or off.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginSwitch {
    pub file: PathBuf,
    /// `User settings`, `Project settings`, `Local settings`.
    pub label: String,
    pub on: bool,
}

/// What `known_marketplaces.json` says about where each marketplace comes from, by name.
pub fn marketplace_sources(profile: &Profile) -> Map<String, Value> {
    json_quietly(&profile.known_marketplaces()).unwrap_or_default()
}

/// The marketplace `name`'s source in `known` as one line; none when it isn't known.
pub fn marketplace_source(known: &Map<String, Value>, name: &str) -> Option<String> {
    let origin = known.get(name)?.get("source")?;
    let text = |key: &str| origin.get(key).and_then(Value::as_str).map(str::to_string);
    match origin.get("source").and_then(Value::as_str) {
        Some("github") => text("repo").map(|repo| format!("github.com/{repo}")),
        _ => text("url")
            .or_else(|| text("repo"))
            .or_else(|| text("path")),
    }
}

/// `manifest`'s text field `key`, when it isn't blank.
pub fn manifest_text(manifest: &Map<String, Value>, key: &str) -> Option<String> {
    manifest
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn known(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn a_marketplace_source_is_one_line_per_kind_of_source() {
        let known = known(json!({
            "on-github": { "source": { "source": "github", "repo": "example/tools" } },
            "on-the-web": { "source": { "source": "url", "url": "https://example.com/market.json" } },
            "on-git": { "source": { "source": "git", "url": "https://example.com/tools.git" } },
            "on-disk": { "source": { "source": "directory", "path": "/w/markets/local" } },
            "empty": { "source": { "source": "github" } },
            "no-source": {}
        }));

        for (name, expected) in [
            ("on-github", Some("github.com/example/tools")),
            ("on-the-web", Some("https://example.com/market.json")),
            ("on-git", Some("https://example.com/tools.git")),
            ("on-disk", Some("/w/markets/local")),
            ("empty", None),
            ("no-source", None),
            ("unknown", None),
        ] {
            assert_eq!(
                marketplace_source(&known, name).as_deref(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn manifest_text_is_trimmed_and_blank_or_non_text_values_are_none() {
        let manifest = known(json!({
            "name": "  review-kit ",
            "blank": "   ",
            "number": 3
        }));

        for (key, expected) in [
            ("name", Some("review-kit")),
            ("blank", None),
            ("number", None),
            ("missing", None),
        ] {
            assert_eq!(manifest_text(&manifest, key).as_deref(), expected, "{key}");
        }
    }
}
