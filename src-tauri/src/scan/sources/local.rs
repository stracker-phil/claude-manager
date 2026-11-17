//! Project (Only You): `CLAUDE.local.md`, `.claude/settings.local.json` and the local-scope MCP servers
//! `.claude.json` keeps for the project.

use crate::scan::claude_dir::Origin;
use crate::scan::files::json_quietly;
use crate::scan::item::Source;
use crate::scan::{Scan, Target, config, context};

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let Some(project) = &target.project else {
        return scan;
    };
    let source = Source::ProjectLocal;
    let origin = Origin {
        source: &source,
        home: target.paths.home(),
        namespace: None,
    };
    context::claude_md(
        &mut scan,
        &origin,
        &project.local_claude_md(),
        "CLAUDE.local.md",
        "CLAUDE.local.md",
    );
    config::settings_file(&mut scan, &source, &project.settings_local(), None);

    // The User source reports a broken `.claude.json`.
    let global_path = target.profile.global_config();
    if let Some(global) = json_quietly(&global_path)
        && let Some(servers) =
            config::project_state(&global, project.root()).and_then(|state| state.get("mcpServers"))
    {
        let disabled = config::disabled_servers_in(&global_path, project.root());
        config::mcp_servers(&mut scan, &source, &global_path, servers, &disabled);
    }
    scan
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::item::ItemType;
    use crate::scan::sources::test_world::{World, path_text, slugs};

    #[test]
    fn local_servers_come_from_the_state_kept_for_the_project_minus_the_switched_off_ones() {
        let world = World::new();
        let app = path_text(&world.path("app"));
        let other = path_text(&world.path("other"));
        world.write_json(
            "home/.claude.json",
            &json!({ "projects": {
                (app): {
                    "mcpServers": {
                        "scratch-db": { "command": "scratch-mcp" },
                        "sandbox": { "command": "sandbox-mcp" }
                    },
                    "disabledMcpServers": ["sandbox"]
                },
                (other): { "mcpServers": { "elsewhere": { "command": "x" } } }
            } }),
        );

        let found = scan(&world.target(Some("app")));

        assert_eq!(slugs(&found, ItemType::McpServer), vec!["scratch-db"]);
        assert!(
            found
                .items
                .iter()
                .all(|item| item.source == Source::ProjectLocal)
        );
    }

    #[test]
    fn local_claude_md_and_settings_are_project_only_you_items() {
        let world = World::new();
        world.write("app/CLAUDE.local.md", "Mine");
        world.write("app/.claude/settings.local.json", r#"{"model":"sonnet"}"#);

        let found = scan(&world.target(Some("app")));

        assert_eq!(
            found
                .items
                .iter()
                .map(|item| (item.item_type, item.slug.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (ItemType::ClaudeMd, "CLAUDE.local.md"),
                (ItemType::Settings, "settings.local.json"),
            ]
        );
        assert!(found.items.iter().all(|item| !item.read_only));
    }
}
