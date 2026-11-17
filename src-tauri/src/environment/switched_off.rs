//! Items Claude Code doesn't start at all in this environment, whatever else decides: the items of a plugin that is
//! turned off, connectors switched off for the project in `/mcp` (`disabledMcpServers` in `.claude.json`), and
//! connectors `claude mcp list` didn't report as connected.

use serde_json::{Map, Value};

use super::ItemState;
use crate::scan::{Item, ItemType, PluginInfo, Source};

const SWITCHED_OFF_FOR_PROJECT: &str = "Turned off for this project in /mcp";

/// The state and its reason when `item` doesn't start at all; `None` when the other rules decide.
pub fn switched_off(
    item: &Item,
    plugins: &[PluginInfo],
    project_state: Option<&Map<String, Value>>,
) -> Option<(ItemState, String)> {
    match &item.source {
        Source::Plugin { id } => {
            let plugin = plugins.iter().find(|plugin| plugin.id == *id)?;
            (!plugin.enabled).then(|| (ItemState::PluginDisabled, plugin_off_reason(plugin)))
        }
        Source::Connectors if item.item_type == ItemType::McpServer => {
            if disabled_for_project(project_state, &item.slug) {
                return Some((ItemState::Disabled, SWITCHED_OFF_FOR_PROJECT.into()));
            }
            unavailable_reason(item).map(|reason| (ItemState::Unavailable, reason))
        }
        _ => None,
    }
}

/// The last switch wins, so the file it names is the one to report.
fn plugin_off_reason(plugin: &PluginInfo) -> String {
    match plugin.switches.last() {
        Some(switch) => format!("Plugin turned off in {}", switch.label),
        None => "Plugin turned off".into(),
    }
}

fn disabled_for_project(project_state: Option<&Map<String, Value>>, server: &str) -> bool {
    project_state
        .and_then(|state| state.get("disabledMcpServers")?.as_array())
        .into_iter()
        .flatten()
        .any(|name| name.as_str() == Some(server))
}

/// Why a connector that `claude mcp list` didn't report as connected doesn't load.
fn unavailable_reason(item: &Item) -> Option<String> {
    let config = item.config.as_ref()?;
    let health = config.get("health").and_then(Value::as_str)?;
    let reason = match health {
        "connected" => return None,
        "needsAuth" => "Not loaded until you sign in with /mcp in Claude Code",
        "failed" => "Not loaded: Claude Code couldn't connect",
        "pending" => "Not loaded yet: still connecting when Claude Code checked",
        "disabled" => "Not loaded: turned off in Claude Code",
        _ => "Not loaded: Claude Code reported no usable status",
    };
    Some(reason.into())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::scan::PluginSwitch;

    const PLUGIN: &str = "review-kit@example-tools";

    fn switch(label: &str, on: bool) -> PluginSwitch {
        PluginSwitch {
            file: PathBuf::from("/w/home/.claude/settings.json"),
            label: label.into(),
            on,
        }
    }

    fn plugin(enabled: bool, switches: Vec<PluginSwitch>) -> PluginInfo {
        PluginInfo {
            id: PLUGIN.into(),
            name: "review-kit".into(),
            root: PathBuf::from("/w/home/.claude/plugins/review-kit"),
            enabled,
            version: None,
            description: None,
            marketplace: "example-tools".into(),
            marketplace_source: None,
            scope: None,
            switches,
        }
    }

    fn plugin_item() -> Item {
        Item::new(
            Source::Plugin { id: PLUGIN.into() },
            ItemType::Skill,
            "review-kit:checklist",
            "review-kit:checklist".into(),
            "checklist".into(),
        )
    }

    fn connector(health: Option<&str>) -> Item {
        Item {
            config: health.map(|health| json!({ "health": health })),
            ..Item::new(
                Source::Connectors,
                ItemType::McpServer,
                "Calendar",
                "Calendar".into(),
                "Calendar".into(),
            )
        }
    }

    fn state_with_disabled(servers: Value) -> Map<String, Value> {
        json!({ "disabledMcpServers": servers })
            .as_object()
            .cloned()
            .unwrap()
    }

    #[test]
    fn an_item_of_a_plugin_that_is_off_names_the_settings_file_that_turned_it_off() {
        let plugins = [plugin(
            false,
            vec![
                switch("User settings", true),
                switch("Local settings", false),
            ],
        )];

        let off = switched_off(&plugin_item(), &plugins, None);

        assert_eq!(
            off,
            Some((
                ItemState::PluginDisabled,
                "Plugin turned off in Local settings".into()
            ))
        );
    }

    #[test]
    fn a_plugin_that_is_off_without_any_switch_gives_a_plain_reason() {
        let plugins = [plugin(false, Vec::new())];

        assert_eq!(
            switched_off(&plugin_item(), &plugins, None),
            Some((ItemState::PluginDisabled, "Plugin turned off".into()))
        );
    }

    #[test]
    fn items_of_a_plugin_that_is_on_or_unknown_are_left_to_the_other_rules() {
        let on = [plugin(true, vec![switch("User settings", true)])];

        assert_eq!(switched_off(&plugin_item(), &on, None), None);
        assert_eq!(switched_off(&plugin_item(), &[], None), None);
    }

    #[test]
    fn a_connector_switched_off_for_the_project_is_disabled() {
        let state = state_with_disabled(json!(["Calendar"]));

        assert_eq!(
            switched_off(&connector(Some("connected")), &[], Some(&state)),
            Some((ItemState::Disabled, SWITCHED_OFF_FOR_PROJECT.into()))
        );
    }

    #[test]
    fn a_connector_is_disabled_only_by_the_state_of_the_open_project() {
        let other = state_with_disabled(json!(["Mail"]));

        assert_eq!(switched_off(&connector(None), &[], None), None);
        assert_eq!(switched_off(&connector(None), &[], Some(&other)), None);
    }

    #[test]
    fn a_connector_that_is_not_connected_is_unavailable_with_the_reason_for_its_health() {
        for (health, reason) in [
            (
                "needsAuth",
                "Not loaded until you sign in with /mcp in Claude Code",
            ),
            ("failed", "Not loaded: Claude Code couldn't connect"),
            (
                "pending",
                "Not loaded yet: still connecting when Claude Code checked",
            ),
            ("disabled", "Not loaded: turned off in Claude Code"),
            (
                "mystery",
                "Not loaded: Claude Code reported no usable status",
            ),
        ] {
            assert_eq!(
                switched_off(&connector(Some(health)), &[], None),
                Some((ItemState::Unavailable, reason.into())),
                "{health}"
            );
        }
    }

    #[test]
    fn a_connected_connector_or_one_without_a_health_stays_active() {
        assert_eq!(switched_off(&connector(Some("connected")), &[], None), None);
        assert_eq!(switched_off(&connector(None), &[], None), None);
    }

    #[test]
    fn a_disabled_connector_wins_over_its_health() {
        let state = state_with_disabled(json!(["Calendar"]));

        let off = switched_off(&connector(Some("failed")), &[], Some(&state));

        assert_eq!(
            off,
            Some((ItemState::Disabled, SWITCHED_OFF_FOR_PROJECT.into()))
        );
    }

    #[test]
    fn servers_of_other_sources_are_never_switched_off_here() {
        let state = state_with_disabled(json!(["db"]));
        let project_server = Item {
            config: Some(json!({ "health": "failed" })),
            ..Item::new(
                Source::Project,
                ItemType::McpServer,
                "db",
                "db".into(),
                "db".into(),
            )
        };
        let connector_rule = Item {
            config: Some(json!({ "health": "failed" })),
            ..Item::new(
                Source::Connectors,
                ItemType::Rule,
                "notes",
                "notes".into(),
                "notes".into(),
            )
        };

        assert_eq!(switched_off(&project_server, &[], Some(&state)), None);
        assert_eq!(switched_off(&connector_rule, &[], Some(&state)), None);
    }
}
