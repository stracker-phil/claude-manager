//! Connectors: MCP servers only Claude Code knows, read from `claude mcp list` (claude.ai connectors and
//! servers built into Claude Code). Servers a file already configures, or a plugin brings, belong to those sources
//! and are left out.

use std::collections::HashSet;

use serde_json::json;

use crate::connectors::listing::{ListedServer, Transport, parse_mcp_list};
use crate::error::AppResult;
use crate::scan::Scan;
use crate::scan::item::{Item, ItemType, Problem, ProblemKind, Source};

/// How `claude mcp list` names the servers plugins bring.
const PLUGIN_PREFIX: &str = "plugin:";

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
    item.description = server.target.clone();
    item.config = Some(json!({
        "transport": server.transport,
        target_key: server.target,
        "health": server.health,
        "status": server.status,
        "issue": server.issue,
    }));
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;
    use crate::scan::sources::test_world::slugs;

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
}
