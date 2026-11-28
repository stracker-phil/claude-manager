//! Managed: what an administrator deploys to this Mac (CLAUDE.md, `.claude/` items, managed settings and MCP
//! servers) and what the organization pushes to the profile from its server (remote settings, policy limits).

use crate::claude_paths::{Profile, tildify};
use crate::scan::claude_dir::{self, Origin};
use crate::scan::files::walk;
use crate::scan::item::Source;
use crate::scan::{Scan, Target, config, context};

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let source = Source::Managed;
    let managed = target.paths.managed();
    let origin = Origin {
        source: &source,
        home: target.paths.home(),
        namespace: None,
    };
    let claude_md = managed.claude_md();
    // One per Mac: the source says where it lives.
    context::claude_md(
        &mut scan,
        &origin,
        &claude_md,
        &tildify(origin.home, &claude_md),
        "CLAUDE.md",
    );
    claude_dir::scan_items(&mut scan, &origin, &managed.item_dirs());

    config::settings_file(&mut scan, &source, &managed.settings(), None);
    for file in walk(&managed.settings_d_dir(), 0, &|name| {
        name.ends_with(".json") && !name.starts_with('.')
    }) {
        config::settings_file(&mut scan, &source, &file, None);
    }
    let mcp_json = managed.mcp_json();
    if let Some(mcp) = scan.read_json(&mcp_json)
        && let Some(servers) = mcp.get("mcpServers")
    {
        config::mcp_servers(&mut scan, &source, &mcp_json, servers, &[]);
    }

    server_pushed(&mut scan, &source, &target.profile);
    scan
}

/// What the organization's server pushes to the profile.
fn server_pushed(scan: &mut Scan, source: &Source, profile: &Profile) {
    config::settings_file(
        scan,
        source,
        &profile.remote_settings(),
        Some("Server-managed settings"),
    );
    config::policy_limits(scan, source, &profile.policy_limits());
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::detail::properties::MASK;
    use crate::scan::item::ItemType;
    use crate::scan::sources::test_world::{World, of_type, path_text, slugs};

    #[test]
    fn each_json_file_in_the_settings_folder_is_a_read_only_settings_item() {
        let world = World::new();
        world.write(
            "managed/managed-settings.d/20-network.json",
            r#"{"env":{}}"#,
        );
        world.write(
            "managed/managed-settings.d/10-security.json",
            r#"{"permissions":{}}"#,
        );
        world.write("managed/managed-settings.d/.hidden.json", "{}");
        world.write("managed/managed-settings.d/notes.txt", "not settings");

        let found = scan(&world.target(None));

        let settings = of_type(&found, ItemType::Settings);
        assert_eq!(
            settings
                .iter()
                .map(|item| (
                    item.slug.as_str(),
                    item.description.as_str(),
                    item.read_only
                ))
                .collect::<Vec<_>>(),
            vec![
                ("10-security.json", "permissions", true),
                ("20-network.json", "env", true),
            ]
        );
    }

    #[test]
    fn managed_mcp_servers_are_managed_items() {
        let world = World::new();
        world.write_json(
            "managed/managed-mcp.json",
            &json!({ "mcpServers": { "audit": { "command": "audit-mcp", "args": ["--strict"] } } }),
        );

        let found = scan(&world.target(None));

        let servers = of_type(&found, ItemType::McpServer);
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].slug, "audit");
        assert_eq!(servers[0].description, "audit-mcp --strict");
        assert_eq!(servers[0].source, Source::Managed);
        assert!(servers[0].read_only);
    }

    #[test]
    fn a_servers_row_masks_the_secrets_in_its_url_or_arguments() {
        let world = World::new();
        world.write_json(
            "managed/managed-mcp.json",
            &json!({ "mcpServers": {
                "audit": { "command": "audit-mcp", "args": ["--token", "abc", "--strict"] },
                "remote": { "url": "https://admin:hunter2@mcp.example.com/mcp?api_key=abc" },
            } }),
        );

        let found = scan(&world.target(None));

        let descriptions: Vec<String> = of_type(&found, ItemType::McpServer)
            .iter()
            .map(|server| server.description.clone())
            .collect();
        assert_eq!(
            descriptions,
            vec![
                format!("audit-mcp --token {MASK} --strict"),
                format!("https://admin:{MASK}@mcp.example.com/mcp?api_key={MASK}"),
            ]
        );
    }

    #[test]
    fn managed_claude_folder_items_are_managed() {
        let world = World::new();
        world.write("managed/.claude/skills/compliance/SKILL.md", "Check it");

        let found = scan(&world.target(None));

        let skills = of_type(&found, ItemType::Skill);
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].slug, "compliance");
        assert_eq!(skills[0].source, Source::Managed);
    }

    #[test]
    fn remote_settings_are_server_managed_settings_followed_by_their_hooks() {
        let world = World::new();
        world.write_json(
            "home/.claude/remote-settings.json",
            &json!({
                "hooks": { "PreToolUse": [
                    { "matcher": "Bash", "hooks": [{ "type": "command", "command": "audit.sh" }] }
                ] },
                "env": {}
            }),
        );

        let found = scan(&world.target(None));

        assert_eq!(
            found
                .items
                .iter()
                .map(|item| (
                    item.item_type,
                    item.slug.as_str(),
                    item.name.as_str(),
                    item.description.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![
                (
                    ItemType::Settings,
                    "remote-settings.json",
                    "Server-managed settings",
                    "hooks, env"
                ),
                (
                    ItemType::Hook,
                    "PreToolUse",
                    "PreToolUse · Bash",
                    "audit.sh"
                ),
            ]
        );
    }

    #[test]
    fn policy_limits_describe_how_many_features_the_organization_restricts() {
        for (limits, expected) in [
            (
                json!({ "restrictions": { "voice": { "allowed": false }, "bridge": { "allowed": true } } }),
                "2 features allowed or blocked by your organization",
            ),
            (
                json!({ "restrictions": { "voice": { "allowed": false } } }),
                "1 feature allowed or blocked by your organization",
            ),
            (
                json!({ "version": 1 }),
                "0 features allowed or blocked by your organization",
            ),
        ] {
            let world = World::new();
            world.write_json("home/.claude/policy-limits.json", &limits);

            let found = scan(&world.target(None));

            assert_eq!(
                slugs(&found, ItemType::Settings),
                vec!["policy-limits.json"]
            );
            assert_eq!(found.items[0].name, "Policy limits", "{limits}");
            assert_eq!(found.items[0].description, expected, "{limits}");
        }
    }

    #[test]
    fn the_managed_claude_md_is_named_by_its_place_with_the_home_as_a_tilde() {
        let world = World::new();
        world.write("managed/CLAUDE.md", "Outside the home");
        world.write(
            "home/Library/Application Support/ClaudeCode/CLAUDE.md",
            "Inside the home",
        );

        let outside = scan(&world.target(None));
        let inside = scan(&world.demo_target(None));

        assert_eq!(
            slugs(&outside, ItemType::ClaudeMd),
            vec![path_text(&world.path("managed/CLAUDE.md")).as_str()]
        );
        assert_eq!(
            slugs(&inside, ItemType::ClaudeMd),
            vec!["~/Library/Application Support/ClaudeCode/CLAUDE.md"]
        );
    }

    #[test]
    fn an_empty_world_has_no_managed_items() {
        assert_eq!(scan(&World::new().target(None)), Scan::default());
    }
}
