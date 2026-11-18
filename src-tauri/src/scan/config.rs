//! Items of Claude Code's JSON files: settings files, the hooks in them and MCP servers.

use std::path::Path;

use serde_json::{Map, Value};

use super::Scan;
use super::files::json_quietly;
use super::item::{Item, ItemType, Source};

/// The settings file at `path` as an item named `name` (else its file name), followed by its hooks. Returns
/// its content for the caller to read more from.
pub(super) fn settings_file(
    scan: &mut Scan,
    source: &Source,
    path: &Path,
    name: Option<&str>,
) -> Option<Map<String, Value>> {
    let settings = scan.read_json(path)?;
    let file_name = file_name(path);
    let mut item = Item::for_file(
        source.clone(),
        ItemType::Settings,
        path,
        file_name.clone(),
        name.map_or(file_name, String::from),
    );
    item.description = if settings.is_empty() {
        "Empty".into()
    } else {
        settings.keys().cloned().collect::<Vec<_>>().join(", ")
    };
    item.config = Some(Value::Object(settings.clone()));
    scan.items.push(item);
    if let Some(hooks_value) = settings.get("hooks") {
        hooks(scan, source, path, hooks_value);
    }
    Some(settings)
}

/// `policy-limits.json`: the features the organization allows or blocks.
pub(super) fn policy_limits(scan: &mut Scan, source: &Source, path: &Path) {
    let Some(policy) = scan.read_json(path) else {
        return;
    };
    let count = policy
        .get("restrictions")
        .and_then(Value::as_object)
        .map_or(0, Map::len);
    let mut item = Item::for_file(
        source.clone(),
        ItemType::Settings,
        path,
        file_name(path),
        "Policy limits".into(),
    );
    let features = if count == 1 { "feature" } else { "features" };
    item.description = format!("{count} {features} allowed or blocked by your organization");
    item.config = Some(Value::Object(policy));
    scan.items.push(item);
}

/// The hook events whose output Claude Code adds to the context (the session start's, a prompt's, a tool's, a
/// subagent's start).
pub const CONTEXT_HOOK_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "SubagentStart",
];

/// Whether what a hook on `event` prints is added to the context, so its cost depends on the output.
pub fn hook_adds_context(event: &str) -> bool {
    CONTEXT_HOOK_EVENTS.contains(&event)
}

/// One hook item per matcher group of each event in `value` (a settings file's `hooks`).
pub(super) fn hooks(scan: &mut Scan, source: &Source, file: &Path, value: &Value) {
    let Some(events) = value.as_object() else {
        return;
    };
    for (event, groups) in events {
        let Some(groups) = groups.as_array() else {
            continue;
        };
        for (index, group) in groups.iter().enumerate() {
            let matcher = group
                .get("matcher")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            let name = if matcher.is_empty() || matcher == "*" {
                event.clone()
            } else {
                format!("{event} · {matcher}")
            };
            let key = format!("{}#{event}/{index}", file.to_string_lossy());
            let mut item = Item::new(source.clone(), ItemType::Hook, &key, event.clone(), name);
            item.path = Some(file.to_path_buf());
            item.description = hook_actions(group).join(" · ");
            item.config = Some(group.clone());
            scan.items.push(item);
        }
    }
}

/// What each hook of a matcher group runs: its command, prompt or type.
fn hook_actions(group: &Value) -> Vec<String> {
    let Some(hooks) = group.get("hooks").and_then(Value::as_array) else {
        return Vec::new();
    };
    hooks
        .iter()
        .filter_map(|hook| {
            ["command", "prompt", "type"]
                .iter()
                .find_map(|key| hook.get(key).and_then(Value::as_str))
                .map(String::from)
        })
        .collect()
}

/// One item per MCP server in `value` (an `mcpServers` object), except the ones in `disabled`.
pub(super) fn mcp_servers(
    scan: &mut Scan,
    source: &Source,
    file: &Path,
    value: &Value,
    disabled: &[String],
) {
    let Some(servers) = value.as_object() else {
        return;
    };
    for (name, config) in servers {
        if disabled.contains(name) {
            continue;
        }
        let key = format!("{}#{name}", file.to_string_lossy());
        let mut item = Item::new(
            source.clone(),
            ItemType::McpServer,
            &key,
            name.clone(),
            name.clone(),
        );
        item.path = Some(file.to_path_buf());
        item.description = server_target(config);
        item.config = Some(config.clone());
        scan.items.push(item);
    }
}

/// A server's URL, or its command line.
fn server_target(config: &Value) -> String {
    if let Some(url) = config.get("url").and_then(Value::as_str) {
        return url.to_string();
    }
    let command = config.get("command").and_then(Value::as_str);
    let args = config
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    command
        .into_iter()
        .chain(args)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The state `.claude.json` keeps for `project`, keyed by its path.
pub(super) fn project_state<'a>(
    global: &'a Map<String, Value>,
    project: &Path,
) -> Option<&'a Map<String, Value>> {
    global
        .get("projects")?
        .as_object()?
        .get(project.to_string_lossy().as_ref())?
        .as_object()
}

/// The MCP servers switched off for `project` (in `/mcp`, or `.mcp.json` servers turned down); Claude Code
/// doesn't start them.
pub(super) fn disabled_servers(global: &Map<String, Value>, project: Option<&Path>) -> Vec<String> {
    let Some(state) = project.and_then(|project| project_state(global, project)) else {
        return Vec::new();
    };
    ["disabledMcpServers", "disabledMcpjsonServers"]
        .iter()
        .filter_map(|key| state.get(*key).and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

/// The MCP servers switched off for `project` in the global config at `path`. Read quietly: the User source
/// reports a broken `.claude.json`.
pub(super) fn disabled_servers_in(path: &Path, project: &Path) -> Vec<String> {
    json_quietly(path)
        .map(|global| disabled_servers(&global, Some(project)))
        .unwrap_or_default()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}
