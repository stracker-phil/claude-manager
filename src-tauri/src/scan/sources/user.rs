//! User: the profile's CLAUDE.md, rules, skills, agents, commands, output styles, settings and user-scope MCP
//! servers (in `.claude.json`).

use crate::claude_paths::ProjectPaths;
use crate::scan::claude_dir::{self, Origin};
use crate::scan::item::Source;
use crate::scan::{Scan, Target, config, context};

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let source = Source::User;
    let profile = &target.profile;
    let origin = Origin {
        source: &source,
        home: target.paths.home(),
        namespace: None,
    };
    context::claude_md(
        &mut scan,
        &origin,
        &profile.claude_md(),
        "CLAUDE.md",
        "CLAUDE.md",
    );
    claude_dir::scan_items(&mut scan, &origin, &profile.item_dirs());
    config::settings_file(&mut scan, &source, &profile.settings(), None);

    let global_path = profile.global_config();
    if let Some(global) = scan.read_json(&global_path) {
        let project = target.project.as_ref().map(ProjectPaths::root);
        let disabled = config::disabled_servers(&global, project);
        if let Some(servers) = global.get("mcpServers") {
            config::mcp_servers(&mut scan, &source, &global_path, servers, &disabled);
        }
    }
    scan
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::item::{ImportState, ItemType, ProblemKind};
    use crate::scan::sources::test_world::{World, path_text, slugs};

    fn sorted(mut slugs: Vec<&str>) -> Vec<&str> {
        slugs.sort_unstable();
        slugs
    }

    #[test]
    fn servers_switched_off_for_the_project_are_left_out() {
        let world = World::new();
        let project = path_text(&world.path("work/app"));
        world.write_json(
            "home/.claude.json",
            &json!({
                "mcpServers": {
                    "docs-search": { "command": "docs-mcp" },
                    "issue-tracker": { "url": "https://mcp.example.com/issues" },
                    "wiki": { "command": "wiki-mcp" }
                },
                "projects": {
                    (project): {
                        "disabledMcpServers": ["docs-search"],
                        "disabledMcpjsonServers": ["issue-tracker"]
                    }
                }
            }),
        );

        let in_project = scan(&world.target(Some("work/app")));
        let elsewhere = scan(&world.target(None));

        assert_eq!(slugs(&in_project, ItemType::McpServer), vec!["wiki"]);
        assert_eq!(
            sorted(slugs(&elsewhere, ItemType::McpServer)),
            vec!["docs-search", "issue-tracker", "wiki"]
        );
    }

    #[test]
    fn a_broken_global_config_is_one_invalid_json_problem() {
        let world = World::new();
        let global = world.write("home/.claude.json", "{ not json");

        let found = scan(&world.target(Some("work/app")));

        assert!(found.items.is_empty());
        assert_eq!(found.problems.len(), 1);
        assert_eq!(found.problems[0].kind, ProblemKind::InvalidJson);
        assert_eq!(found.problems[0].path, Some(global));
    }

    #[test]
    fn synced_skills_are_not_user_skills() {
        let world = World::new();
        world.write("home/.claude/skills/mine/SKILL.md", "Mine");
        world.write("home/.claude/skills/synced/team/shared/SKILL.md", "Shared");

        let found = scan(&world.target(None));

        assert_eq!(slugs(&found, ItemType::Skill), vec!["mine"]);
    }

    #[test]
    fn rules_resolve_their_imports_relative_to_the_rule() {
        let world = World::new();
        world.write("home/.claude/rules/style.md", "Follow @shared/base.md.\n");
        world.write("home/.claude/rules/shared/base.md", "Be kind");

        let found = scan(&world.target(None));

        let rule = found
            .items
            .iter()
            .find(|item| item.slug == "style.md")
            .expect("the rule");
        assert_eq!(rule.imports.len(), 1);
        assert_eq!(rule.imports[0].reference, "shared/base.md");
        assert_eq!(rule.imports[0].state, ImportState::Loaded);
        assert_eq!(rule.imports[0].text, "Be kind");
    }
}
