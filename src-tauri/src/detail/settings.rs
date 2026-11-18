//! A settings file as readable groups: General (model, output style), Permissions, Environment (secrets
//! masked), Hooks, Plugins, MCP servers, a policy file's Restrictions, then every other key under Other. Each known
//! key says what it does (`setting_keys`).

use serde_json::{Map, Value};

use super::config::{matcher_of, target_of};
use super::properties::{
    Property, PropertyGroup, PropertyValue, compact, generic, label_for, masked_pairs,
};
use super::setting_keys::{
    ALLOWED, BLOCKED, ENV, GENERAL, KnownKey, MCP, PERMISSIONS, PLUGINS_OFF, PLUGINS_ON,
    hook_event, other_description,
};

/// Keys a group of their own shows.
const GROUPED: &[&str] = &[
    "permissions",
    "env",
    "hooks",
    "enabledPlugins",
    "mcpServers",
    "restrictions",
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
        group("Restrictions", restrictions(settings.get("restrictions"))),
    ];
    let other = settings
        .iter()
        .filter(|(key, _)| {
            !GROUPED.contains(&key.as_str())
                && !GENERAL.iter().chain(MCP).any(|(known, ..)| known == key)
        })
        .map(|(key, value)| {
            Property::new(key, &label_for(key), generic(value)).described(other_description(key))
        })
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

fn known_rows(map: &Map<String, Value>, keys: &[KnownKey]) -> Vec<Property> {
    keys.iter()
        .filter_map(|(key, label, description)| {
            let value = map.get(*key)?;
            let value = match value {
                Value::Array(items) => {
                    PropertyValue::code_list(items.iter().map(compact).collect())
                }
                other => generic(other),
            };
            (!value.is_empty())
                .then(|| Property::new(key, label, value).described(Some(description)))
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
            .filter(|(key, _)| !PERMISSIONS.iter().any(|(known, ..)| known == key))
            .map(|(key, value)| Property::new(key, &label_for(key), generic(value))),
    );
    rows
}

fn env(value: Option<&Value>) -> Vec<Property> {
    value
        .map(masked_pairs)
        .filter(|pairs| !pairs.is_empty())
        .map(|pairs| Property::new("env", "Variables", pairs).described(Some(ENV)))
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
            .described(hook_event(event))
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
    [
        ("enabled", "On", true, PLUGINS_ON),
        ("disabled", "Off", false, PLUGINS_OFF),
    ]
    .into_iter()
    .map(|(key, label, on, description)| {
        Property::new(
            key,
            label,
            PropertyValue::List {
                items: named(on),
                code: false,
            },
        )
        .described(Some(description))
    })
    .filter(|row| !row.value.is_empty())
    .collect()
}

/// A policy file's restriction: Allowed or Blocked by its `allowed` flag, otherwise the raw value.
fn restrictions(value: Option<&Value>) -> Vec<Property> {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(feature, restriction)| {
            let value = match restriction.get("allowed").and_then(Value::as_bool) {
                Some(true) => PropertyValue::text(ALLOWED),
                Some(false) => PropertyValue::text(BLOCKED),
                None => generic(restriction),
            };
            Property::new(
                &format!("restrictions.{feature}"),
                &label_for(feature),
                value,
            )
        })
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
                row("model", "Model", PropertyValue::text("opus")).described(Some(
                    "The model new sessions start with, until you pick another with /model"
                )),
                row(
                    "outputStyle",
                    "Output style",
                    PropertyValue::text("Concise")
                )
                .described(Some("The output style that shapes how Claude answers")),
                row(
                    "cleanupPeriodDays",
                    "Keep transcripts (days)",
                    PropertyValue::text("30")
                )
                .described(Some(
                    "How long Claude Code keeps session transcripts before it deletes them"
                )),
                row(
                    "alwaysThinkingEnabled",
                    "Always think",
                    PropertyValue::text("On")
                )
                .described(Some(
                    "Whether Claude thinks before it answers, in every session"
                )),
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
                row("allow", "Allow", list(&["Bash(git status)", "Read"], true))
                    .described(Some("Tool uses Claude runs without asking")),
                row("deny", "Deny", list(&["Read(./.env)"], true))
                    .described(Some("Tool uses Claude never runs")),
                row(
                    "defaultMode",
                    "Default mode",
                    PropertyValue::text("acceptEdits")
                )
                .described(Some("The permission mode new sessions start in")),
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
            )
            .described(Some("Environment variables every session gets"))]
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
                )
                .described(Some(
                    "After Claude used a tool; its output joins the context"
                )),
                row("hooks.Stop", "Stop", list(&["say done"], true))
                    .described(Some("When Claude finishes its answer")),
                row("hooks.Notification", "Notification", list(&["Ping"], true))
                    .described(Some("When Claude Code notifies you")),
            ]
        );
    }

    #[test]
    fn every_known_hook_event_says_when_it_fires_and_an_unknown_one_says_nothing() {
        let events = [
            ("SessionStart", true),
            ("UserPromptSubmit", true),
            ("PreToolUse", false),
            ("PostToolUse", true),
            ("SubagentStart", true),
            ("SubagentStop", false),
            ("Stop", false),
            ("Notification", false),
            ("PreCompact", false),
            ("SessionEnd", false),
        ];
        let with_event = |event: &str| {
            let mut hooks = Map::new();
            hooks.insert(event.into(), json!([{ "hooks": [{ "command": "x" }] }]));
            let mut settings = Map::new();
            settings.insert("hooks".into(), Value::Object(hooks));
            readable(&settings)
        };
        for (event, joins_context) in events {
            let groups = with_event(event);

            let description = group(&groups, "Hooks").rows[0].description.clone();

            assert!(description.is_some(), "{event}");
            assert_eq!(
                description
                    .unwrap()
                    .ends_with("its output joins the context"),
                joins_context,
                "{event}"
            );
        }
        let unknown = with_event("Teleport");
        assert_eq!(group(&unknown, "Hooks").rows[0].description, None);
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
                row("enabled", "On", list(&["review-kit", "solo"], false))
                    .described(Some("Plugins this file turns on")),
                row("disabled", "Off", list(&["lint-helpers"], false))
                    .described(Some("Plugins this file turns off")),
            ]
        );
    }

    #[test]
    fn a_plugins_group_with_only_enabled_ones_has_no_off_row() {
        let groups = groups_of(json!({ "enabledPlugins": { "a@example-tools": true } }));

        assert_eq!(
            group(&groups, "Plugins").rows,
            [row("enabled", "On", list(&["a"], false))
                .described(Some("Plugins this file turns on"))]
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
                )
                .described(Some(
                    "Starts every server of the project’s .mcp.json without asking"
                )),
                row(
                    "enabledMcpjsonServers",
                    "Approved project servers",
                    list(&["notes-index"], true)
                )
                .described(Some("Servers of the project’s .mcp.json you approved")),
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
                )
                .described(Some("Whether tips show while Claude works")),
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
                )
                .described(Some("What Claude Code shows in its status line")),
            ]
        );
        assert_eq!(titles(&groups), ["General", "Other"]);
    }

    #[test]
    fn a_key_the_app_does_not_know_under_other_has_no_description() {
        let groups = groups_of(json!({ "theme": "dark" }));

        assert_eq!(
            group(&groups, "Other").rows,
            [row("theme", "Theme", PropertyValue::text("dark"))]
        );
    }

    #[test]
    fn restrictions_read_allowed_or_blocked_and_never_land_under_other() {
        let groups = groups_of(json!({
            "restrictions": {
                "remote_control": { "allowed": false },
                "web_search": { "allowed": true },
                "voice_mode": { "note": "pending" },
            }
        }));

        assert_eq!(titles(&groups), ["Restrictions"]);
        assert_eq!(
            group(&groups, "Restrictions").rows,
            [
                row(
                    "restrictions.remote_control",
                    "Remote control",
                    PropertyValue::text("Blocked")
                ),
                row(
                    "restrictions.web_search",
                    "Web search",
                    PropertyValue::text("Allowed")
                ),
                row(
                    "restrictions.voice_mode",
                    "Voice mode",
                    PropertyValue::Pairs {
                        pairs: vec![Pair {
                            key: "note".into(),
                            value: "pending".into(),
                            masked: false
                        }]
                    }
                ),
            ]
        );
    }

    #[test]
    fn empty_restrictions_make_no_group() {
        assert_eq!(
            groups_of(json!({ "restrictions": {} })),
            Vec::<PropertyGroup>::new()
        );
    }

    #[test]
    fn other_description_names_the_keys_the_app_knows_and_none_for_the_rest() {
        for (key, expected) in [
            (
                "statusLine",
                Some("What Claude Code shows in its status line"),
            ),
            ("disableAllHooks", Some("Turns off every hook")),
            ("forceLoginMethod", Some("The only way you may sign in")),
            (
                "companyAnnouncements",
                Some("Messages your organization shows when Claude Code starts"),
            ),
            (
                "spinnerTipsEnabled",
                Some("Whether tips show while Claude works"),
            ),
            ("autoUpdates", Some("Whether Claude Code updates itself")),
            ("theme", None),
            ("model", None),
        ] {
            assert_eq!(other_description(key), expected, "{key}");
        }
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
