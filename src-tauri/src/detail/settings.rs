//! A settings file as readable groups: General (model, output style), Permissions, Environment (secrets
//! masked), Hooks, Plugins, MCP servers, then every other key under Other.

use serde_json::{Map, Value};

use super::config::{matcher_of, target_of};
use super::properties::{
    Property, PropertyGroup, PropertyValue, compact, generic, label_for, masked_pairs,
};

/// `(key, label)` of the keys General shows first, in this order.
const GENERAL: &[(&str, &str)] = &[
    ("model", "Model"),
    ("outputStyle", "Output style"),
    ("language", "Language"),
    ("apiKeyHelper", "API key helper"),
    ("cleanupPeriodDays", "Keep transcripts (days)"),
    ("includeCoAuthoredBy", "Co-authored-by line"),
    ("alwaysThinkingEnabled", "Always think"),
];
const PERMISSIONS: &[(&str, &str)] = &[
    ("allow", "Allow"),
    ("ask", "Ask"),
    ("deny", "Deny"),
    ("defaultMode", "Default mode"),
    ("additionalDirectories", "More folders"),
];
/// The MCP keys of a settings file; `mcpServers` (managed MCP files) is listed per server.
const MCP: &[(&str, &str)] = &[
    ("enableAllProjectMcpServers", "Approve all project servers"),
    ("enabledMcpjsonServers", "Approved project servers"),
    ("disabledMcpjsonServers", "Turned down project servers"),
    ("allowedMcpServers", "Allowed servers"),
    ("deniedMcpServers", "Denied servers"),
];
/// Keys a group of their own shows.
const GROUPED: &[&str] = &[
    "permissions",
    "env",
    "hooks",
    "enabledPlugins",
    "mcpServers",
];

pub fn readable(settings: &Map<String, Value>) -> Vec<PropertyGroup> {
    let mut groups = vec![
        group("General", known_rows(settings, GENERAL)),
        group("Permissions", permissions(settings.get("permissions"))),
        group("Environment", env(settings.get("env"))),
        group("Hooks", hooks(settings.get("hooks"))),
        group("Plugins", plugins(settings.get("enabledPlugins"))),
        group(
            "MCP servers",
            known_rows(settings, MCP)
                .into_iter()
                .chain(servers(settings.get("mcpServers")))
                .collect(),
        ),
    ];
    let other = settings
        .iter()
        .filter(|(key, _)| {
            !GROUPED.contains(&key.as_str())
                && !GENERAL.iter().chain(MCP).any(|(known, _)| known == key)
        })
        .map(|(key, value)| Property::new(key, &label_for(key), generic(value)))
        .filter(|row| !row.value.is_empty())
        .collect();
    groups.push(group("Other", other));
    groups.retain(|group| !group.rows.is_empty());
    groups
}

fn group(title: &str, rows: Vec<Property>) -> PropertyGroup {
    PropertyGroup {
        title: title.into(),
        rows,
    }
}

fn known_rows(map: &Map<String, Value>, keys: &[(&str, &str)]) -> Vec<Property> {
    keys.iter()
        .filter_map(|(key, label)| {
            let value = map.get(*key)?;
            let value = match value {
                Value::Array(items) => {
                    PropertyValue::code_list(items.iter().map(compact).collect())
                }
                other => generic(other),
            };
            (!value.is_empty()).then(|| Property::new(key, label, value))
        })
        .collect()
}

fn permissions(value: Option<&Value>) -> Vec<Property> {
    let Some(map) = value.and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut rows = known_rows(map, PERMISSIONS);
    rows.extend(
        map.iter()
            .filter(|(key, _)| !PERMISSIONS.iter().any(|(known, _)| known == key))
            .map(|(key, value)| Property::new(key, &label_for(key), generic(value))),
    );
    rows
}

fn env(value: Option<&Value>) -> Vec<Property> {
    value
        .map(masked_pairs)
        .filter(|pairs| !pairs.is_empty())
        .map(|pairs| Property::new("env", "Variables", pairs))
        .into_iter()
        .collect()
}

/// One row per event: what each matcher group runs, `matcher → command`.
fn hooks(value: Option<&Value>) -> Vec<Property> {
    let Some(events) = value.and_then(Value::as_object) else {
        return Vec::new();
    };
    events
        .iter()
        .map(|(event, groups)| {
            Property::new(
                &format!("hooks.{event}"),
                event,
                PropertyValue::code_list(hook_actions(groups)),
            )
        })
        .collect()
}

/// What each hook of an event's matcher groups runs, `matcher → command`; a `*` matcher left out.
fn hook_actions(groups: &Value) -> Vec<String> {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|group| {
            let matcher = matcher_of(group).filter(|matcher| *matcher != "*");
            group
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(move |hook| {
                    let action = hook_action(hook);
                    match matcher {
                        Some(matcher) => format!("{matcher} → {action}"),
                        None => action,
                    }
                })
        })
        .collect()
}

/// What a hook runs: its command, prompt or type.
pub fn hook_action(hook: &Value) -> String {
    ["command", "prompt", "type"]
        .iter()
        .find_map(|key| hook.get(*key).and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

/// Enabled and turned-off plugins, by name (the marketplace left out).
fn plugins(value: Option<&Value>) -> Vec<Property> {
    let Some(map) = value.and_then(Value::as_object) else {
        return Vec::new();
    };
    let named = |on: bool| -> Vec<String> {
        map.iter()
            .filter(|(_, enabled)| enabled.as_bool() == Some(on))
            .map(|(id, _)| id.split('@').next().unwrap_or(id).to_string())
            .collect()
    };
    [("enabled", "On", true), ("disabled", "Off", false)]
        .into_iter()
        .map(|(key, label, on)| {
            Property::new(
                key,
                label,
                PropertyValue::List {
                    items: named(on),
                    code: false,
                },
            )
        })
        .filter(|row| !row.value.is_empty())
        .collect()
}

/// A managed MCP file's servers: each by name with its target.
fn servers(value: Option<&Value>) -> Vec<Property> {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, config)| {
            Property::new(
                &format!("mcpServers.{name}"),
                name,
                PropertyValue::code(target_of(config)),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::detail::properties::{MASK, Pair};

    fn groups_of(settings: Value) -> Vec<PropertyGroup> {
        readable(settings.as_object().expect("settings are an object"))
    }

    fn titles(groups: &[PropertyGroup]) -> Vec<&str> {
        groups.iter().map(|group| group.title.as_str()).collect()
    }

    fn group<'a>(groups: &'a [PropertyGroup], title: &str) -> &'a PropertyGroup {
        groups
            .iter()
            .find(|group| group.title == title)
            .unwrap_or_else(|| panic!("no group `{title}`"))
    }

    fn list(items: &[&str], code: bool) -> PropertyValue {
        PropertyValue::List {
            items: items.iter().map(|item| item.to_string()).collect(),
            code,
        }
    }

    fn row(key: &str, label: &str, value: PropertyValue) -> Property {
        Property::new(key, label, value)
    }

    #[test]
    fn a_full_settings_file_reads_as_groups_in_a_fixed_order() {
        let groups = groups_of(json!({
            "theme": "dark",
            "mcpServers": { "notes-index": { "command": "node", "args": ["a.js"] } },
            "enabledPlugins": { "review-kit@example-tools": true },
            "hooks": { "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }] },
            "env": { "EXAMPLE_LOG_LEVEL": "info" },
            "permissions": { "allow": ["Read"] },
            "model": "opus",
        }));

        assert_eq!(
            titles(&groups),
            [
                "General",
                "Permissions",
                "Environment",
                "Hooks",
                "Plugins",
                "MCP servers",
                "Other"
            ]
        );
    }

    #[test]
    fn general_lists_the_known_keys_in_their_own_order_with_labels() {
        let groups = groups_of(json!({
            "alwaysThinkingEnabled": true,
            "outputStyle": "Concise",
            "model": "opus",
            "cleanupPeriodDays": 30,
        }));

        assert_eq!(
            group(&groups, "General").rows,
            [
                row("model", "Model", PropertyValue::text("opus")),
                row(
                    "outputStyle",
                    "Output style",
                    PropertyValue::text("Concise")
                ),
                row(
                    "cleanupPeriodDays",
                    "Keep transcripts (days)",
                    PropertyValue::text("30")
                ),
                row(
                    "alwaysThinkingEnabled",
                    "Always think",
                    PropertyValue::text("On")
                ),
            ]
        );
        assert_eq!(titles(&groups), ["General"]);
    }

    #[test]
    fn permissions_list_the_rules_then_any_other_key() {
        let groups = groups_of(json!({
            "permissions": {
                "deny": ["Read(./.env)"],
                "customMode": "strict",
                "allow": ["Bash(git status)", "Read"],
                "defaultMode": "acceptEdits",
            }
        }));

        assert_eq!(
            group(&groups, "Permissions").rows,
            [
                row("allow", "Allow", list(&["Bash(git status)", "Read"], true)),
                row("deny", "Deny", list(&["Read(./.env)"], true)),
                row(
                    "defaultMode",
                    "Default mode",
                    PropertyValue::text("acceptEdits")
                ),
                row("customMode", "Custom mode", PropertyValue::text("strict")),
            ]
        );
    }

    #[test]
    fn environment_variables_with_secret_names_are_masked() {
        let groups = groups_of(json!({
            "env": { "EXAMPLE_API_TOKEN": "abc", "EXAMPLE_LOG_LEVEL": "info" }
        }));

        assert_eq!(
            group(&groups, "Environment").rows,
            [row(
                "env",
                "Variables",
                PropertyValue::Pairs {
                    pairs: vec![
                        Pair {
                            key: "EXAMPLE_API_TOKEN".into(),
                            value: MASK.into(),
                            masked: true
                        },
                        Pair {
                            key: "EXAMPLE_LOG_LEVEL".into(),
                            value: "info".into(),
                            masked: false
                        },
                    ]
                }
            )]
        );
    }

    #[test]
    fn hooks_show_one_row_per_event_with_matcher_arrow_command() {
        let groups = groups_of(json!({
            "hooks": {
                "PostToolUse": [
                    { "matcher": "Edit|Write", "hooks": [
                        { "type": "command", "command": "fmt" },
                        { "type": "command", "command": "lint" }
                    ] },
                    { "matcher": "*", "hooks": [{ "type": "command", "command": "log" }] },
                ],
                "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }],
                "Notification": [{ "matcher": "  ", "hooks": [{ "type": "prompt", "prompt": "Ping" }] }],
            }
        }));

        assert_eq!(
            group(&groups, "Hooks").rows,
            [
                row(
                    "hooks.PostToolUse",
                    "PostToolUse",
                    list(&["Edit|Write → fmt", "Edit|Write → lint", "log"], true)
                ),
                row("hooks.Stop", "Stop", list(&["say done"], true)),
                row("hooks.Notification", "Notification", list(&["Ping"], true)),
            ]
        );
    }

    #[test]
    fn plugins_show_the_enabled_ones_on_and_the_turned_off_ones_off_by_name() {
        let groups = groups_of(json!({
            "enabledPlugins": {
                "review-kit@example-tools": true,
                "lint-helpers@example-tools": false,
                "solo": true,
                "odd@example-tools": "yes",
            }
        }));

        assert_eq!(
            group(&groups, "Plugins").rows,
            [
                row("enabled", "On", list(&["review-kit", "solo"], false)),
                row("disabled", "Off", list(&["lint-helpers"], false)),
            ]
        );
    }

    #[test]
    fn a_plugins_group_with_only_enabled_ones_has_no_off_row() {
        let groups = groups_of(json!({ "enabledPlugins": { "a@example-tools": true } }));

        assert_eq!(
            group(&groups, "Plugins").rows,
            [row("enabled", "On", list(&["a"], false))]
        );
    }

    #[test]
    fn mcp_keys_and_managed_servers_share_a_group_and_servers_show_their_target() {
        let groups = groups_of(json!({
            "mcpServers": {
                "notes-index": { "command": "node", "args": ["tools/a.js", "--fast"] },
                "docs": { "type": "http", "url": "https://docs.example.com/mcp" },
            },
            "enableAllProjectMcpServers": true,
            "enabledMcpjsonServers": ["notes-index"],
        }));

        assert_eq!(titles(&groups), ["MCP servers"]);
        assert_eq!(
            group(&groups, "MCP servers").rows,
            [
                row(
                    "enableAllProjectMcpServers",
                    "Approve all project servers",
                    PropertyValue::text("On")
                ),
                row(
                    "enabledMcpjsonServers",
                    "Approved project servers",
                    list(&["notes-index"], true)
                ),
                row(
                    "mcpServers.notes-index",
                    "notes-index",
                    PropertyValue::code("node tools/a.js --fast")
                ),
                row(
                    "mcpServers.docs",
                    "docs",
                    PropertyValue::code("https://docs.example.com/mcp")
                ),
            ]
        );
    }

    #[test]
    fn unknown_keys_land_under_other_with_a_label_and_the_grouped_ones_do_not() {
        let groups = groups_of(json!({
            "spinnerTipsEnabled": false,
            "statusLine": { "type": "command", "command": "echo hi" },
            "includeCoAuthoredBy": false,
        }));

        assert_eq!(
            group(&groups, "Other").rows,
            [
                row(
                    "spinnerTipsEnabled",
                    "Spinner tips enabled",
                    PropertyValue::text("Off")
                ),
                row(
                    "statusLine",
                    "Status line",
                    PropertyValue::Pairs {
                        pairs: vec![
                            Pair {
                                key: "type".into(),
                                value: "command".into(),
                                masked: false
                            },
                            Pair {
                                key: "command".into(),
                                value: "echo hi".into(),
                                masked: false
                            },
                        ]
                    }
                ),
            ]
        );
        assert_eq!(titles(&groups), ["General", "Other"]);
    }

    #[test]
    fn empty_settings_and_empty_values_make_no_groups() {
        assert_eq!(groups_of(json!({})), Vec::<PropertyGroup>::new());
        assert_eq!(
            groups_of(json!({
                "model": "",
                "permissions": {},
                "env": {},
                "hooks": {},
                "enabledPlugins": {},
                "note": [],
            })),
            Vec::<PropertyGroup>::new()
        );
    }

    #[test]
    fn what_a_hook_runs_is_its_command_else_its_prompt_else_its_type() {
        for (hook, expected) in [
            (json!({ "command": "say done", "prompt": "x" }), "say done"),
            (json!({ "type": "prompt", "prompt": "Ping" }), "Ping"),
            (json!({ "type": "agent" }), "agent"),
            (json!({}), ""),
        ] {
            assert_eq!(hook_action(&hook), expected, "{hook}");
        }
    }
}
