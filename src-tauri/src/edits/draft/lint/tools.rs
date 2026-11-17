//! Tool names in `tools`, `allowed-tools` and `disallowedTools` that Claude Code doesn't know: a typo there
//! silently takes the tool away (or leaves it allowed). Known are the schema's built-in tools, a built-in tool with
//! a specifier (`Bash(git diff:*)`) and MCP tools (`mcp__server` or `mcp__server__tool`).

use serde_json::Value;

use super::Subject;
use crate::detail::facts::{Issue, Severity};
use crate::scan::schema::schema;

const MCP_PREFIX: &str = "mcp__";

pub fn issues(subject: &Subject, catalog: &[String]) -> Vec<Issue> {
    schema()
        .fields(subject.item_type)
        .iter()
        .filter(|spec| spec.lists_tools)
        .filter_map(|spec| {
            let unknown: Vec<String> = entries(subject.field(&spec.key)?)
                .into_iter()
                .filter(|tool| !is_known(tool, catalog))
                .map(|tool| format!("“{tool}”"))
                .collect();
            let message = match unknown.len() {
                0 => return None,
                1 => format!("Unknown tool {}", unknown[0]),
                _ => format!("Unknown tools {}", unknown.join(", ")),
            };
            Some(Issue::new(Severity::Warning, Some(&spec.key), message))
        })
        .collect()
}

/// A list's entries, or a comma-separated string's; commas inside a specifier's parentheses stay in it.
fn entries(value: &Value) -> Vec<String> {
    match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect(),
        Value::String(text) => split_outside_parentheses(text),
        _ => Vec::new(),
    }
}

fn split_outside_parentheses(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                found.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    found.push(current);
    found
        .into_iter()
        .map(|tool| tool.trim().to_string())
        .filter(|tool| !tool.is_empty())
        .collect()
}

fn is_known(tool: &str, catalog: &[String]) -> bool {
    let built_in = |name: &str| catalog.iter().any(|known| known == name);
    if let Some(server_and_tool) = tool.strip_prefix(MCP_PREFIX) {
        return is_mcp_name(server_and_tool);
    }
    match tool.split_once('(') {
        Some((name, rest)) => built_in(name) && rest.ends_with(')'),
        None => built_in(tool),
    }
}

/// `server` or `server__tool`; a tool part may use `*`.
fn is_mcp_name(server_and_tool: &str) -> bool {
    let (server, tool) = match server_and_tool.split_once("__") {
        Some((server, tool)) => (server, Some(tool)),
        None => (server_and_tool, None),
    };
    let allowed = |part: &str, star: bool| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || (star && c == '*'))
    };
    allowed(server, false) && tool.is_none_or(|tool| allowed(tool, true))
}
