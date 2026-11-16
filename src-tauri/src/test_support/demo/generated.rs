//! The demo world's files built from its data: each profile's `.claude.json`, the projects' `.mcp.json` and the
//! installed plugins list.

use serde_json::{Map, Value, json};

use super::DemoWorld;
use super::servers::{ACME_LOCAL_SERVERS, DemoServer, Transport, USER_SERVERS, WORK_SERVERS};

pub const PLUGIN_ID: &str = "review-kit@example-tools";
const PLUGIN_VERSION: &str = "1.2.0";
const INSTALLED_AT: &str = "2026-09-01T10:00:00.000Z";

/// The default profile's `.claude.json`: user-scope MCP servers and a local-scope server for acme-api.
pub fn default_global_config(world: &DemoWorld) -> Value {
    json!({
        "numStartups": 42,
        "mcpServers": servers_config(USER_SERVERS),
        "projects": {
            path_key(&world.northwind()): { "allowedTools": [] },
            path_key(&world.acme()): {
                "allowedTools": [],
                "mcpServers": servers_config(ACME_LOCAL_SERVERS)
            }
        }
    })
}

/// The Work profile's `.claude.json`, inside its folder.
pub fn work_global_config() -> Value {
    json!({
        "numStartups": 7,
        "mcpServers": servers_config(WORK_SERVERS)
    })
}

/// A project's `.mcp.json`, one server per line.
pub fn project_mcp_json(servers: &[DemoServer]) -> String {
    let lines: Vec<String> = servers
        .iter()
        .map(|server| format!("    {}: {}", quoted(server.name), inline_config(server)))
        .collect();
    format!(
        "{{\n  \"mcpServers\": {{\n{}\n  }}\n}}\n",
        lines.join(",\n")
    )
}

fn servers_config(servers: &[DemoServer]) -> Value {
    let map: Map<String, Value> = servers
        .iter()
        .map(|server| (server.name.to_string(), server_config(server)))
        .collect();
    Value::Object(map)
}

fn server_config(server: &DemoServer) -> Value {
    match server.transport {
        Transport::Stdio { command, args } => json!({ "command": command, "args": args }),
        Transport::Http { url } => json!({ "type": "http", "url": url }),
    }
}

/// `server`'s entry on one line, spaced like a hand-written config.
fn inline_config(server: &DemoServer) -> String {
    match server.transport {
        Transport::Stdio { command, args } => {
            let args: Vec<String> = args.iter().map(|arg| quoted(arg)).collect();
            format!(
                "{{ \"command\": {}, \"args\": [{}] }}",
                quoted(command),
                args.join(", ")
            )
        }
        Transport::Http { url } => format!("{{ \"type\": \"http\", \"url\": {} }}", quoted(url)),
    }
}

fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

/// `plugins/installed_plugins.json` of a profile with the demo plugin.
pub fn installed_plugins(world: &DemoWorld) -> Value {
    json!({
        "version": 2,
        "plugins": {
            PLUGIN_ID: [{
                "scope": "user",
                "installPath": path_key(&world.plugin_dir()),
                "version": PLUGIN_VERSION,
                "installedAt": INSTALLED_AT,
                "lastUpdated": INSTALLED_AT
            }]
        }
    })
}

/// The plugin's folder inside a profile's plugins folder.
pub fn plugin_subdir() -> String {
    format!("cache/example-tools/review-kit/{PLUGIN_VERSION}")
}

fn path_key(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}
