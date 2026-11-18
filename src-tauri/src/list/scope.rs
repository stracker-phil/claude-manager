//! What the detail pane shows while a sidebar group is selected and no row is (`group_scope` builds it for every
//! group); here a plugin's facts: whether it is on and which settings file decides, version, marketplace and where
//! that comes from, how it was installed, its folder.

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::environment::profiles::tildify;
use crate::scan::{PluginInfo, Scan, Source};

/// A sidebar group's summary.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ScopeSummary {
    /// What the group is: `Source`, `Plugin`, `Type`; the kind line and the facts table's name.
    pub kind: String,
    pub title: String,
    /// What the source is, a plugin's description, how a type loads.
    pub lead: Option<String>,
    pub facts: Vec<ScopeFact>,
    /// The files its items are read from, as `~` paths; the last line says how many more when there are many.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub files: Vec<String>,
}

/// One labeled fact of a summary.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ScopeFact {
    pub label: String,
    pub value: String,
    /// Machine text (a folder, a repository), in the monospaced font.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub code: bool,
}

impl ScopeFact {
    pub fn text(label: &str, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            code: false,
        }
    }

    fn code(label: &str, value: impl Into<String>) -> Self {
        Self {
            code: true,
            ..Self::text(label, value)
        }
    }
}

/// The summary of the sidebar group keyed `group`: a plugin's facts; none for other groups.
pub fn scope_summary(scan: &Scan, group: Option<&str>, home: &Path) -> Option<ScopeSummary> {
    let key = group?;
    let plugin = scan.plugins.iter().find(|plugin| {
        Source::Plugin {
            id: plugin.id.clone(),
        }
        .key()
            == key
    })?;
    Some(plugin_summary(plugin, home))
}

fn plugin_summary(plugin: &PluginInfo, home: &Path) -> ScopeSummary {
    let mut facts = vec![ScopeFact::text("Status", status(plugin))];
    if let Some(version) = &plugin.version {
        facts.push(ScopeFact::text("Version", version.clone()));
    }
    if !plugin.marketplace.is_empty() {
        facts.push(ScopeFact::text("Marketplace", plugin.marketplace.clone()));
    }
    if let Some(source) = &plugin.marketplace_source {
        facts.push(ScopeFact::code("Comes from", source.clone()));
    }
    if let Some(scope) = &plugin.scope {
        facts.push(ScopeFact::text("Installed", installed(scope)));
    }
    if plugin.switches.is_empty() {
        facts.push(ScopeFact::text(
            "Settings",
            "No settings file names it, so it is on",
        ));
    }
    facts.extend(plugin.switches.iter().map(|switch| {
        ScopeFact::text(
            &switch.label,
            if switch.on {
                "Turns it on"
            } else {
                "Turns it off"
            },
        )
    }));
    facts.push(ScopeFact::code("Folder", tildify(home, &plugin.root)));
    ScopeSummary {
        kind: "Plugin".into(),
        title: plugin.name.clone(),
        lead: plugin.description.clone(),
        facts,
        files: Vec::new(),
    }
}

/// `On`, or `Off · turned off in User settings` (the last settings file that names it decides).
fn status(plugin: &PluginInfo) -> String {
    match (plugin.enabled, plugin.switches.last()) {
        (true, _) => "On".into(),
        (false, Some(switch)) => format!("Off · turned off in {}", switch.label),
        (false, None) => "Off".into(),
    }
}

fn installed(scope: &str) -> String {
    match scope {
        "user" => "For you, in every project".into(),
        "project" => "For this project, shared".into(),
        "local" => "For this project, only you".into(),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::scan::PluginSwitch;

    const HOME: &str = "/w/home";
    const PLUGIN_KEY: &str = "plugin:review-kit@example-tools";

    fn switch(label: &str, on: bool) -> PluginSwitch {
        PluginSwitch {
            file: PathBuf::from("/w/home/.claude/settings.json"),
            label: label.into(),
            on,
        }
    }

    fn plugin() -> PluginInfo {
        PluginInfo {
            id: "review-kit@example-tools".into(),
            name: "review-kit".into(),
            root: PathBuf::from("/w/home/.claude/plugins/cache/review-kit"),
            enabled: true,
            version: Some("1.2.0".into()),
            description: Some("Checks pull requests.".into()),
            marketplace: "example-tools".into(),
            marketplace_source: Some("github.com/example/claude-tools".into()),
            scope: Some("user".into()),
            switches: vec![switch("User settings", true)],
        }
    }

    fn scan_with(plugin: PluginInfo) -> Scan {
        Scan {
            plugins: vec![plugin],
            ..Scan::default()
        }
    }

    fn summary(plugin: PluginInfo, group: Option<&str>) -> Option<ScopeSummary> {
        scope_summary(&scan_with(plugin), group, Path::new(HOME))
    }

    fn fact(label: &str, value: &str, code: bool) -> ScopeFact {
        ScopeFact {
            label: label.into(),
            value: value.into(),
            code,
        }
    }

    #[test]
    fn a_plugin_that_is_on_lists_where_it_comes_from_and_which_file_turns_it_on() {
        let shown = summary(plugin(), Some(PLUGIN_KEY)).unwrap();

        assert_eq!(
            shown,
            ScopeSummary {
                kind: "Plugin".into(),
                files: Vec::new(),
                title: "review-kit".into(),
                lead: Some("Checks pull requests.".into()),
                facts: vec![
                    fact("Status", "On", false),
                    fact("Version", "1.2.0", false),
                    fact("Marketplace", "example-tools", false),
                    fact("Comes from", "github.com/example/claude-tools", true),
                    fact("Installed", "For you, in every project", false),
                    fact("User settings", "Turns it on", false),
                    fact("Folder", "~/.claude/plugins/cache/review-kit", true),
                ],
            }
        );
    }

    #[test]
    fn a_plugin_that_is_off_says_which_settings_file_turned_it_off() {
        let off = PluginInfo {
            enabled: false,
            switches: vec![
                switch("User settings", true),
                switch("Project settings", false),
            ],
            scope: Some("project".into()),
            ..plugin()
        };

        let facts = summary(off, Some(PLUGIN_KEY)).unwrap().facts;

        assert_eq!(
            facts[0],
            fact("Status", "Off · turned off in Project settings", false)
        );
        assert_eq!(
            facts[4],
            fact("Installed", "For this project, shared", false)
        );
        assert_eq!(facts[5], fact("User settings", "Turns it on", false));
        assert_eq!(facts[6], fact("Project settings", "Turns it off", false));
    }

    #[test]
    fn a_plugin_no_settings_file_names_is_on_and_says_so_in_a_settings_fact() {
        let unnamed = PluginInfo {
            switches: Vec::new(),
            ..plugin()
        };

        let facts = summary(unnamed, Some(PLUGIN_KEY)).unwrap().facts;

        assert!(facts.contains(&fact(
            "Settings",
            "No settings file names it, so it is on",
            false
        )));
        assert_eq!(facts[0], fact("Status", "On", false));
    }

    #[test]
    fn a_plugin_that_is_off_without_any_switch_is_plainly_off() {
        let off = PluginInfo {
            enabled: false,
            switches: Vec::new(),
            ..plugin()
        };

        let facts = summary(off, Some(PLUGIN_KEY)).unwrap().facts;

        assert_eq!(facts[0], fact("Status", "Off", false));
    }

    #[test]
    fn facts_the_plugin_does_not_have_are_left_out() {
        let bare = PluginInfo {
            version: None,
            description: None,
            marketplace: String::new(),
            marketplace_source: None,
            scope: None,
            switches: vec![switch("Local settings", true)],
            root: PathBuf::from("/elsewhere/lint-helpers"),
            ..plugin()
        };

        let shown = summary(bare, Some(PLUGIN_KEY)).unwrap();

        assert_eq!(shown.lead, None);
        assert_eq!(
            shown.facts,
            vec![
                fact("Status", "On", false),
                fact("Local settings", "Turns it on", false),
                fact("Folder", "/elsewhere/lint-helpers", true),
            ]
        );
    }

    #[test]
    fn an_install_scope_the_app_does_not_know_is_shown_as_written() {
        let odd = PluginInfo {
            scope: Some("managed".into()),
            ..plugin()
        };

        let facts = summary(odd, Some(PLUGIN_KEY)).unwrap().facts;

        assert!(facts.contains(&fact("Installed", "managed", false)));
    }

    #[test]
    fn groups_that_are_no_plugin_have_no_summary() {
        for group in [
            None,
            Some("user"),
            Some("all"),
            Some("plugin:other@example-tools"),
        ] {
            assert_eq!(summary(plugin(), group), None, "{group:?}");
        }
    }

    #[test]
    fn a_summary_serializes_with_the_names_the_page_reads_and_code_only_when_true() {
        let shown = ScopeSummary {
            kind: "Plugin".into(),
            files: Vec::new(),
            title: "review-kit".into(),
            lead: None,
            facts: vec![
                fact("Status", "On", false),
                fact("Folder", "~/.claude/plugins/review-kit", true),
            ],
        };

        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!({
                "kind": "Plugin",
                "title": "review-kit",
                "lead": null,
                "facts": [
                    { "label": "Status", "value": "On" },
                    { "label": "Folder", "value": "~/.claude/plugins/review-kit", "code": true },
                ]
            })
        );
    }

    #[test]
    fn a_summary_lists_its_files_only_when_it_has_some() {
        let shown = ScopeSummary {
            kind: "Source".into(),
            title: "User".into(),
            lead: None,
            facts: Vec::new(),
            files: vec!["~/.claude/CLAUDE.md".into(), "and 3 more".into()],
        };

        assert_eq!(
            serde_json::to_value(&shown).unwrap(),
            json!({
                "kind": "Source",
                "title": "User",
                "lead": null,
                "facts": [],
                "files": ["~/.claude/CLAUDE.md", "and 3 more"],
            })
        );
    }
}
