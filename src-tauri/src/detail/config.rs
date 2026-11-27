//! The readable rows of an MCP server's and a hook's JSON entry; secrets in environment variables and headers
//! masked.

use serde_json::Value;

use super::properties::{
    Property, PropertyGroup, PropertyValue, compact, generic, label_for, masked_pairs,
};
use super::secrets::{masked_args, masked_url};
use super::settings::hook_action;

/// Keys `server_rows` shows itself; the others follow under their own labels.
const SERVER_KEYS: &[&str] = &[
    "type",
    "transport",
    "command",
    "args",
    "url",
    "env",
    "headers",
    "status",
    "health",
    "issue",
];

pub fn server_groups(config: &Value) -> Vec<PropertyGroup> {
    vec![PropertyGroup {
        title: "Server".into(),
        rows: server_rows(config),
    }]
}

/// Transport, command and arguments or URL, variables and headers (masked), the health `claude mcp list`
/// reported, then any other key.
pub fn server_rows(config: &Value) -> Vec<Property> {
    let Some(map) = config.as_object() else {
        return Vec::new();
    };
    let text = |key: &str| map.get(key).and_then(Value::as_str).map(str::trim);
    let mut rows = vec![Property::new(
        "transport",
        "Transport",
        PropertyValue::text(transport(config)),
    )];
    if let Some(command) = text("command") {
        rows.push(Property::new(
            "command",
            "Command",
            PropertyValue::code(command),
        ));
    }
    if let Some(args) = map.get("args").and_then(Value::as_array) {
        let values: Vec<String> = args.iter().map(compact).collect();
        rows.push(Property::new(
            "args",
            "Arguments",
            PropertyValue::code_list(masked_args(&values)),
        ));
    }
    if let Some(url) = text("url") {
        rows.push(Property::new(
            "url",
            "URL",
            PropertyValue::code(masked_url(url)),
        ));
    }
    for (key, label) in [("env", "Variables"), ("headers", "Headers")] {
        if let Some(value) = map.get(key) {
            rows.push(Property::new(key, label, masked_pairs(value)));
        }
    }
    if let Some(status) = text("status").or(text("health")) {
        rows.push(Property::new(
            "status",
            "Status",
            PropertyValue::text(status),
        ));
    }
    if let Some(issue) = text("issue") {
        rows.push(Property::new("issue", "Issue", PropertyValue::text(issue)));
    }
    rows.extend(
        map.iter()
            .filter(|(key, _)| !SERVER_KEYS.contains(&key.as_str()))
            .map(|(key, value)| Property::new(key, &label_for(key), generic(value))),
    );
    rows.retain(|row| !row.value.is_empty());
    rows
}

/// `stdio`, `HTTP`, `SSE`, a built-in server or a claude.ai connector: the entry's `type` or `transport`, else what
/// its keys imply.
fn transport(config: &Value) -> String {
    let named = ["type", "transport"]
        .iter()
        .find_map(|key| config.get(*key).and_then(Value::as_str));
    match named.map(str::to_ascii_lowercase).as_deref() {
        Some("http") => "HTTP".into(),
        Some("sse") => "SSE".into(),
        Some("stdio") => "stdio".into(),
        Some("builtin") => "Built into Claude Code".into(),
        Some("connector") => "claude.ai connector".into(),
        Some(other) => other.into(),
        None if config.get("url").is_some() => "HTTP".into(),
        None => "stdio".into(),
    }
}

/// A server's URL, or its command line.
pub fn target_of(config: &Value) -> String {
    if let Some(url) = config.get("url").and_then(Value::as_str) {
        return masked_url(url);
    }
    let command = config.get("command").and_then(Value::as_str);
    let args: Vec<String> = config
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    command
        .map(str::to_string)
        .into_iter()
        .chain(masked_args(&args))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The event and matcher, then what each hook of the group runs.
pub fn hook_groups(event: &str, config: &Value) -> Vec<PropertyGroup> {
    let mut when = vec![Property::new("event", "Event", PropertyValue::text(event))];
    if let Some(matcher) = matcher_of(config) {
        let value = if matcher == "*" {
            PropertyValue::text("Every tool")
        } else {
            PropertyValue::code(matcher)
        };
        when.push(Property::new("matcher", "Matcher", value));
    }
    let runs = config
        .get("hooks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .flat_map(|(index, hook)| hook_rows(index, hook))
        .collect();
    vec![
        PropertyGroup {
            title: "When".into(),
            rows: when,
        },
        PropertyGroup {
            title: "Runs".into(),
            rows: runs,
        },
    ]
    .into_iter()
    .filter(|group| !group.rows.is_empty())
    .collect()
}

/// A matcher group's matcher, trimmed; `None` when it has none.
pub fn matcher_of(group: &Value) -> Option<&str> {
    group
        .get("matcher")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|matcher| !matcher.is_empty())
}

fn hook_rows(index: usize, hook: &Value) -> Vec<Property> {
    let kind = hook
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("command");
    let prompt = kind == "prompt";
    let label = if prompt { "Prompt" } else { "Command" };
    let action = hook_action(hook);
    let mut rows = vec![Property::new(
        &format!("hooks.{index}"),
        label,
        if prompt {
            PropertyValue::text(action)
        } else {
            PropertyValue::code(action)
        },
    )];
    if let Some(timeout) = hook.get("timeout").and_then(Value::as_u64) {
        rows.push(Property::new(
            &format!("hooks.{index}.timeout"),
            "Timeout",
            PropertyValue::text(format!("{timeout} s")),
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::detail::properties::{MASK, Pair};

    fn list(items: &[&str], code: bool) -> PropertyValue {
        PropertyValue::List {
            items: items.iter().map(|item| item.to_string()).collect(),
            code,
        }
    }

    fn pairs(entries: &[(&str, &str, bool)]) -> PropertyValue {
        PropertyValue::Pairs {
            pairs: entries
                .iter()
                .map(|(key, value, masked)| Pair {
                    key: key.to_string(),
                    value: value.to_string(),
                    masked: *masked,
                })
                .collect(),
        }
    }

    fn row(key: &str, label: &str, value: PropertyValue) -> Property {
        Property::new(key, label, value)
    }

    #[test]
    fn a_stdio_server_shows_its_command_arguments_and_masked_variables() {
        let config = json!({
            "command": "npx",
            "args": ["-y", "@example/postgres-mcp"],
            "env": { "EXAMPLE_DB_PASSWORD": "hunter2", "EXAMPLE_LOG_LEVEL": "info" },
        });

        assert_eq!(
            server_rows(&config),
            [
                row("transport", "Transport", PropertyValue::text("stdio")),
                row("command", "Command", PropertyValue::code("npx")),
                row(
                    "args",
                    "Arguments",
                    list(&["-y", "@example/postgres-mcp"], true)
                ),
                row(
                    "env",
                    "Variables",
                    pairs(&[
                        ("EXAMPLE_DB_PASSWORD", MASK, true),
                        ("EXAMPLE_LOG_LEVEL", "info", false)
                    ])
                ),
            ]
        );
    }

    #[test]
    fn an_http_server_shows_its_url_and_masked_headers() {
        let config = json!({
            "type": "http",
            "url": "https://docs.example.com/mcp",
            "headers": { "Authorization": "Bearer abc", "Accept": "text/plain" },
        });

        assert_eq!(
            server_rows(&config),
            [
                row("transport", "Transport", PropertyValue::text("HTTP")),
                row(
                    "url",
                    "URL",
                    PropertyValue::code("https://docs.example.com/mcp")
                ),
                row(
                    "headers",
                    "Headers",
                    pairs(&[
                        ("Authorization", MASK, true),
                        ("Accept", "text/plain", false)
                    ])
                ),
            ]
        );
    }

    #[test]
    fn the_transport_is_the_named_one_or_what_the_keys_imply() {
        for (config, expected) in [
            (json!({ "type": "http" }), "HTTP"),
            (json!({ "type": "HTTP" }), "HTTP"),
            (json!({ "transport": "sse" }), "SSE"),
            (json!({ "transport": "builtIn" }), "Built into Claude Code"),
            (json!({ "transport": "connector" }), "claude.ai connector"),
            (
                json!({ "type": "stdio", "url": "https://example.com" }),
                "stdio",
            ),
            (json!({ "type": "websocket" }), "websocket"),
            (json!({ "url": "https://example.com/mcp" }), "HTTP"),
            (json!({ "command": "node" }), "stdio"),
            (json!({}), "stdio"),
        ] {
            let rows = server_rows(&config);

            assert_eq!(
                rows[0],
                row("transport", "Transport", PropertyValue::text(expected)),
                "{config}"
            );
        }
    }

    #[test]
    fn a_connector_shows_its_status_issue_and_leaves_the_raw_health_out() {
        let config = json!({
            "transport": "http",
            "url": "https://calendar.example.com/mcp",
            "health": "needsAuth",
            "status": "Needs authentication",
            "issue": null,
        });

        assert_eq!(
            server_rows(&config),
            [
                row("transport", "Transport", PropertyValue::text("HTTP")),
                row(
                    "url",
                    "URL",
                    PropertyValue::code("https://calendar.example.com/mcp")
                ),
                row(
                    "status",
                    "Status",
                    PropertyValue::text("Needs authentication")
                ),
            ]
        );
    }

    #[test]
    fn a_health_without_a_status_is_the_status_and_an_issue_follows_it() {
        let config = json!({ "command": "node", "health": "connected", "issue": "Timed out" });

        let rows = server_rows(&config);

        assert_eq!(
            rows[2..],
            [
                row("status", "Status", PropertyValue::text("connected")),
                row("issue", "Issue", PropertyValue::text("Timed out")),
            ]
        );
    }

    #[test]
    fn other_server_keys_follow_with_a_label_and_empty_ones_are_left_out() {
        let config = json!({
            "command": "node",
            "timeout": 30,
            "alwaysAllow": ["read"],
            "note": "",
        });

        assert_eq!(
            server_rows(&config),
            [
                row("transport", "Transport", PropertyValue::text("stdio")),
                row("command", "Command", PropertyValue::code("node")),
                row("timeout", "Timeout", PropertyValue::text("30")),
                row("alwaysAllow", "Always allow", list(&["read"], false)),
            ]
        );
    }

    #[test]
    fn a_server_entry_that_is_no_object_has_no_rows_and_one_empty_server_group() {
        assert_eq!(server_rows(&json!("npx")), Vec::<Property>::new());
        assert_eq!(
            server_groups(&json!("npx")),
            [PropertyGroup {
                title: "Server".into(),
                rows: vec![]
            }]
        );
    }

    #[test]
    fn the_server_group_is_titled_server() {
        let groups = server_groups(&json!({ "command": "node" }));

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Server");
        assert_eq!(groups[0].rows.len(), 2);
    }

    #[test]
    fn a_servers_target_is_its_url_else_its_command_line() {
        for (config, expected) in [
            (
                json!({ "url": "https://example.com/mcp", "command": "x" }),
                "https://example.com/mcp",
            ),
            (
                json!({ "command": "npx", "args": ["-y", "pkg", 5] }),
                "npx -y pkg",
            ),
            (json!({ "command": "node" }), "node"),
            (json!({ "args": ["a"] }), "a"),
            (json!({}), ""),
        ] {
            assert_eq!(target_of(&config), expected, "{config}");
        }
    }

    #[test]
    fn a_server_masks_secrets_in_its_arguments_and_url() {
        let stdio = json!({
            "command": "npx",
            "args": ["-y", "pkg", "--api-key=abc", "--token", "xyz"],
        });
        let http = json!({ "url": "https://admin:hunter2@example.com/mcp?token=abc&page=2" });

        assert_eq!(
            server_rows(&stdio)[2],
            row(
                "args",
                "Arguments",
                list(
                    &["-y", "pkg", &format!("--api-key={MASK}"), "--token", MASK],
                    true
                )
            )
        );
        assert_eq!(
            server_rows(&http)[1],
            row(
                "url",
                "URL",
                PropertyValue::code(format!(
                    "https://admin:{MASK}@example.com/mcp?token={MASK}&page=2"
                ))
            )
        );
    }

    #[test]
    fn a_servers_target_masks_secrets() {
        assert_eq!(
            target_of(&json!({ "url": "https://example.com/mcp?api_key=abc" })),
            format!("https://example.com/mcp?api_key={MASK}")
        );
        assert_eq!(
            target_of(&json!({ "command": "npx", "args": ["pkg", "--token=abc"] })),
            format!("npx pkg --token={MASK}")
        );
    }

    #[test]
    fn a_hook_shows_when_it_runs_and_what_it_runs() {
        let config = json!({
            "matcher": "Edit|Write",
            "hooks": [
                { "type": "command", "command": "bunx prettier --write", "timeout": 10 },
                { "type": "prompt", "prompt": "Check the diff" },
            ],
        });

        assert_eq!(
            hook_groups("PostToolUse", &config),
            [
                PropertyGroup {
                    title: "When".into(),
                    rows: vec![
                        row("event", "Event", PropertyValue::text("PostToolUse")),
                        row("matcher", "Matcher", PropertyValue::code("Edit|Write")),
                    ],
                },
                PropertyGroup {
                    title: "Runs".into(),
                    rows: vec![
                        row(
                            "hooks.0",
                            "Command",
                            PropertyValue::code("bunx prettier --write")
                        ),
                        row("hooks.0.timeout", "Timeout", PropertyValue::text("10 s")),
                        row("hooks.1", "Prompt", PropertyValue::text("Check the diff")),
                    ],
                },
            ]
        );
    }

    #[test]
    fn a_star_matcher_reads_every_tool_and_a_missing_or_blank_one_is_left_out() {
        let star = hook_groups("PreToolUse", &json!({ "matcher": "*", "hooks": [] }));
        let blank = hook_groups("Stop", &json!({ "matcher": "  ", "hooks": [] }));
        let missing = hook_groups("Stop", &json!({}));

        assert_eq!(
            star,
            [PropertyGroup {
                title: "When".into(),
                rows: vec![
                    row("event", "Event", PropertyValue::text("PreToolUse")),
                    row("matcher", "Matcher", PropertyValue::text("Every tool")),
                ],
            }]
        );
        for groups in [blank, missing] {
            assert_eq!(
                groups,
                [PropertyGroup {
                    title: "When".into(),
                    rows: vec![row("event", "Event", PropertyValue::text("Stop"))],
                }]
            );
        }
    }

    #[test]
    fn a_hook_without_a_type_is_a_command() {
        let groups = hook_groups("Stop", &json!({ "hooks": [{ "command": "say done" }] }));

        assert_eq!(groups.len(), 2);
        assert_eq!(
            groups[1],
            PropertyGroup {
                title: "Runs".into(),
                rows: vec![row("hooks.0", "Command", PropertyValue::code("say done"))],
            }
        );
    }
}
