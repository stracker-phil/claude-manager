//! Connectors: MCP servers only Claude Code knows, read from `claude mcp list` (claude.ai connectors and
//! servers built into Claude Code). Servers a file already configures, or a plugin brings, belong to those sources
//! and are left out. `claude mcp list` never prints the built-in Chrome server; `built_in` adds it when the
//! profile's `.claude.json` switches it on.

use std::collections::HashSet;

use serde_json::json;

use crate::connectors::listing::{ListedServer, Transport, parse_mcp_list};
use crate::detail::secrets::masked_args;
use crate::error::AppResult;
use crate::scan::files::json_quietly;
use crate::scan::item::{Item, ItemType, Problem, ProblemKind, Source};
use crate::scan::{Scan, Target};

/// How `claude mcp list` names the servers plugins bring.
const PLUGIN_PREFIX: &str = "plugin:";
/// The browser server built into Claude Code.
pub const CHROME_SERVER: &str = "claude-in-chrome";
/// The `.claude.json` switch that turns it on for the profile.
const CHROME_SWITCH: &str = "claudeInChromeDefaultEnabled";

/// The servers built into Claude Code that `claude mcp list` doesn't print: Chrome, when the profile's
/// `.claude.json` switches it on. Read quietly: the User source reports a broken file.
pub fn built_in(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let on = json_quietly(&target.profile.global_config())
        .and_then(|global| global.get(CHROME_SWITCH)?.as_bool())
        .unwrap_or(false);
    if on {
        let mut item = Item::new(
            Source::Connectors,
            ItemType::McpServer,
            CHROME_SERVER,
            CHROME_SERVER.into(),
            CHROME_SERVER.into(),
        );
        item.description = "Built into Claude Code".into();
        item.config = Some(json!({
            "transport": "builtIn",
            "health": "connected",
            "status": "Enabled",
            "issue": null,
        }));
        scan.items.push(item);
    }
    scan
}

/// The connectors in `listing` (the output of `claude mcp list`, or why it failed) that none of `found` is.
pub fn scan(listing: AppResult<String>, found: &[Item]) -> Scan {
    let mut scan = Scan::default();
    let output = match listing {
        Ok(output) => output,
        Err(e) => {
            scan.problem(Problem {
                path: None,
                kind: ProblemKind::ConnectorsUnavailable,
                message: e.to_string(),
                item: None,
            });
            return scan;
        }
    };
    let configured: HashSet<&str> = found
        .iter()
        .filter(|item| item.item_type == ItemType::McpServer)
        .map(|item| item.slug.as_str())
        .collect();
    scan.items = parse_mcp_list(&output)
        .into_iter()
        .filter(|server| {
            !server.name.starts_with(PLUGIN_PREFIX) && !configured.contains(server.name.as_str())
        })
        .map(connector)
        .collect();
    scan
}

fn connector(server: ListedServer) -> Item {
    let mut item = Item::new(
        Source::Connectors,
        ItemType::McpServer,
        &server.name,
        server.name.clone(),
        server.name.clone(),
    );
    let target_key = if server.transport == Transport::Stdio {
        "command"
    } else {
        "url"
    };
    let target = masked_target(&server.target);
    item.description = target.clone();
    item.config = Some(json!({
        "transport": server.transport,
        target_key: target,
        "health": server.health,
        "status": server.status,
        "issue": server.issue,
    }));
    item
}

/// The command line or URL `claude mcp list` printed, with passwords, tokens and keys masked as the detail masks a
/// configured server's.
fn masked_target(target: &str) -> String {
    let words: Vec<String> = target.split_whitespace().map(str::to_string).collect();
    masked_args(&words).join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::properties::MASK;
    use crate::error::AppError;
    use crate::scan::sources::test_world::{World, slugs};

    const CALENDAR: &str = "claude.ai Example Calendar: https://calendar.example.com/mcp (HTTP) - ! Needs authentication";

    fn configured(item_type: ItemType, slug: &str) -> Item {
        Item::new(
            Source::User,
            item_type,
            slug,
            slug.to_string(),
            slug.to_string(),
        )
    }

    fn chrome_items(flag: Option<serde_json::Value>) -> Vec<Item> {
        let world = World::new();
        if let Some(flag) = flag {
            world.write_json("home/.claude.json", &json!({ (CHROME_SWITCH): flag }));
        }
        built_in(&world.target(None)).items
    }

    #[test]
    fn chrome_is_a_built_in_connector_only_when_the_flag_is_true() {
        for (flag, listed) in [
            (Some(json!(true)), true),
            (Some(json!(false)), false),
            (Some(json!("true")), false),
            (None, false),
        ] {
            let items = chrome_items(flag.clone());

            assert_eq!(items.len(), usize::from(listed), "{flag:?}");
        }
    }

    #[test]
    fn the_built_in_chrome_connector_is_connected_and_marked_built_in() {
        let items = chrome_items(Some(json!(true)));

        let chrome = &items[0];
        assert_eq!(chrome.id, "connectors/mcp-server/claude-in-chrome");
        assert_eq!(chrome.source, Source::Connectors);
        assert_eq!(chrome.description, "Built into Claude Code");
        assert_eq!(
            chrome.config,
            Some(json!({
                "transport": "builtIn",
                "health": "connected",
                "status": "Enabled",
                "issue": null,
            }))
        );
    }

    #[test]
    fn a_listing_that_also_prints_chrome_does_not_add_it_twice() {
        let chrome = chrome_items(Some(json!(true)));
        let output = "claude-in-chrome: built-in - ✓ Connected\n\
                      helper: npx helper-mcp - ✓ Connected\n";

        let found = scan(Ok(output.into()), &chrome);

        assert_eq!(slugs(&found, ItemType::McpServer), vec!["helper"]);
    }

    #[test]
    fn a_failed_listing_is_one_connectors_unavailable_problem_and_no_items() {
        let found = scan(Err(AppError::Io("boom".into())), &[]);

        assert!(found.items.is_empty());
        assert_eq!(
            found.problems,
            vec![Problem {
                path: None,
                kind: ProblemKind::ConnectorsUnavailable,
                message: "File error: boom".into(),
                item: None,
            }]
        );
    }

    #[test]
    fn plugin_servers_and_servers_a_file_configures_are_left_out() {
        let output = format!(
            "Checking MCP server health...\n\n\
             docs-search: npx -y @example/docs-search-mcp - ✓ Connected\n\
             plugin:review-kit:linter: npx lint-mcp - ✓ Connected\n\
             helper: npx helper-mcp - ✓ Connected\n\
             {CALENDAR}\n"
        );
        let found_items = [
            configured(ItemType::McpServer, "docs-search"),
            configured(ItemType::Skill, "helper"),
        ];

        let found = scan(Ok(output), &found_items);

        assert_eq!(
            slugs(&found, ItemType::McpServer),
            vec!["helper", "claude.ai Example Calendar"]
        );
        assert!(found.problems.is_empty());
    }

    #[test]
    fn a_connector_carries_what_the_listing_reported() {
        let output = format!(
            "{CALENDAR}\n\
             local-tool: node tool.js - ✗ Failed to connect — spawn ENOENT\n"
        );

        let found = scan(Ok(output), &[]);

        let calendar = &found.items[0];
        assert_eq!(
            calendar.id,
            "connectors/mcp-server/claude.ai Example Calendar"
        );
        assert_eq!(calendar.source, Source::Connectors);
        assert!(calendar.read_only);
        assert_eq!(calendar.path, None);
        assert_eq!(calendar.description, "https://calendar.example.com/mcp");
        assert_eq!(
            calendar.config,
            Some(json!({
                "transport": "http",
                "url": "https://calendar.example.com/mcp",
                "health": "needsAuth",
                "status": "Needs authentication",
                "issue": null,
            }))
        );
        assert_eq!(
            found.items[1].config,
            Some(json!({
                "transport": "stdio",
                "command": "node tool.js",
                "health": "failed",
                "status": "Failed to connect",
                "issue": "spawn ENOENT",
            }))
        );
    }

    #[test]
    fn secrets_in_a_connectors_url_or_command_line_are_masked_in_its_row_and_config() {
        let output = "remote: https://admin:hunter2@mcp.example.com/mcp?token=abc (HTTP) - ✓ Connected\n\
                      local: npx tool-mcp --api-key sk-demo-123 --mode fast - ✓ Connected\n";

        let found = scan(Ok(output.into()), &[]);

        let remote = &found.items[0];
        let url = format!("https://admin:{MASK}@mcp.example.com/mcp?token={MASK}");
        assert_eq!(remote.description, url);
        assert_eq!(remote.config.as_ref().unwrap()["url"], json!(url));
        let local = &found.items[1];
        let command = format!("npx tool-mcp --api-key {MASK} --mode fast");
        assert_eq!(local.description, command);
        assert_eq!(local.config.as_ref().unwrap()["command"], json!(command));
    }
}
