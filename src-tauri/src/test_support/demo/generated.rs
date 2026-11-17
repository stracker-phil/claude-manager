//! The demo world's files built from its data: each profile's `.claude.json`, the projects' `.mcp.json`, the
//! installed plugins list and the known marketplaces.

use serde_json::{Map, Value, json};

use super::DemoWorld;
use super::servers::{ACME_LOCAL_SERVERS, DemoServer, Transport, USER_SERVERS, WORK_SERVERS};

pub const PLUGIN_ID: &str = "review-kit@example-tools";
/// Installed outside the profile and turned off in the user settings.
pub const DEV_PLUGIN_ID: &str = "lint-helpers@example-tools";
const PLUGIN_VERSION: &str = "1.2.0";
const DEV_PLUGIN_VERSION: &str = "0.4.1";
const INSTALLED_AT: &str = "2026-09-01T10:00:00.000Z";
/// `lastStartTime` of the projects in `.claude.json`, newest first: Harbor Site, Northwind Notes, acme-api.
const STARTED: [i64; 3] = [1_793_000_000_000, 1_792_000_000_000, 1_791_000_000_000];
/// The claude.ai connector acme-api switched off in `/mcp`.
pub const SWITCHED_OFF_CONNECTOR: &str = "claude.ai Example Drive";

/// The default profile's `.claude.json`: user-scope MCP servers, the built-in Chrome server switched on, and per
/// project when it last started, a local-scope server and a connector switched off for acme-api; plus a project
/// whose folder is gone and one only this file knows (Harbor Site).
pub fn default_global_config(world: &DemoWorld) -> Value {
    json!({
        "numStartups": 42,
        "claudeInChromeDefaultEnabled": true,
        "mcpServers": servers_config(USER_SERVERS),
        "projects": {
            path_key(&world.northwind()): { "allowedTools": [], "lastStartTime": STARTED[1] },
            path_key(&world.acme()): {
                "allowedTools": [],
                "lastStartTime": STARTED[2],
                "mcpServers": servers_config(ACME_LOCAL_SERVERS),
                "disabledMcpServers": [SWITCHED_OFF_CONNECTOR]
            },
            path_key(&world.harbor()): { "allowedTools": [], "lastStartTime": STARTED[0] },
            path_key(&world.root().join("projects/retired-prototype")): {
                "allowedTools": [],
                "lastStartTime": STARTED[0] + 1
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

/// `plugins/installed_plugins.json` of a profile with the demo plugins: review-kit in the profile's cache,
/// lint-helpers in a folder outside it.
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
            }],
            DEV_PLUGIN_ID: [{
                "scope": "user",
                "installPath": path_key(&world.dev_plugin_dir()),
                "version": DEV_PLUGIN_VERSION,
                "installedAt": INSTALLED_AT,
                "lastUpdated": INSTALLED_AT
            }]
        }
    })
}

/// `plugins/known_marketplaces.json`: where the example-tools marketplace comes from.
pub fn known_marketplaces(world: &DemoWorld) -> Value {
    json!({
        "example-tools": {
            "source": { "source": "github", "repo": "example/claude-tools" },
            "installLocation": path_key(&world.default_profile().plugins_dir().join("marketplaces/example-tools")),
            "lastUpdated": INSTALLED_AT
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
