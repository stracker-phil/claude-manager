//! Project: the CLAUDE.md files of the project, its parent folders and its subfolders, `.claude/` with its
//! items and settings, and `.mcp.json`.

use std::path::PathBuf;

use crate::claude_paths::{ProjectPaths, tildify};
use crate::scan::claude_dir::{self, Origin};
use crate::scan::files::{relative_slug, walk_limited};
use crate::scan::item::Source;
use crate::scan::{Scan, Target, config, context};

const CLAUDE_MD: &str = "CLAUDE.md";
/// Folders that never hold project instructions but can be huge; hidden folders are skipped anyway.
pub const SKIPPED_FOLDERS: &[&str] = &[
    "node_modules",
    "vendor",
    "dist",
    "build",
    "out",
    "target",
    "coverage",
    "Pods",
    "DerivedData",
    "__pycache__",
    "venv",
];
const NESTED_DEPTH: usize = 8;
/// Entries looked at in the search for nested CLAUDE.md files, so a huge project can't stall the scan.
const NESTED_BUDGET: usize = 60_000;

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let Some(project) = &target.project else {
        return scan;
    };
    let source = Source::Project;
    let origin = Origin {
        source: &source,
        home: target.paths.home(),
        namespace: None,
    };
    claude_mds(&mut scan, &origin, project);
    claude_dir::scan_items(&mut scan, &origin, &project.item_dirs());
    config::settings_file(&mut scan, &source, &project.settings(), None);
    project_mcp(&mut scan, &source, target, project);
    scan
}

/// The CLAUDE.md files of the parent folders, the project and its subfolders.
fn claude_mds(scan: &mut Scan, origin: &Origin, project: &ProjectPaths) {
    for file in project.ancestor_claude_mds() {
        if file.is_file() {
            let name = context::parent_folder_name(&file);
            context::claude_md(scan, origin, &file, &tildify(origin.home, &file), &name);
        }
    }
    context::claude_md(scan, origin, &project.claude_md(), CLAUDE_MD, CLAUDE_MD);
    let dot_claude_md = ".claude/CLAUDE.md";
    context::claude_md(
        scan,
        origin,
        &project.dot_claude_md(),
        dot_claude_md,
        dot_claude_md,
    );
    for file in nested_claude_mds(project) {
        let slug = relative_slug(project.root(), &file);
        context::claude_md(scan, origin, &file, &slug, &slug);
    }
}

/// The servers in `.mcp.json`, except the ones turned down for the project.
fn project_mcp(scan: &mut Scan, source: &Source, target: &Target, project: &ProjectPaths) {
    let mcp_json = project.mcp_json();
    if let Some(mcp) = scan.read_json(&mcp_json) {
        let disabled = config::disabled_servers_in(&target.profile.global_config(), project.root());
        if let Some(servers) = mcp.get("mcpServers") {
            config::mcp_servers(scan, source, &mcp_json, servers, &disabled);
        }
    }
}

/// CLAUDE.md files in subfolders, which load when Claude works there.
fn nested_claude_mds(project: &ProjectPaths) -> Vec<PathBuf> {
    let root_file = project.claude_md();
    walk_limited(
        project.root(),
        NESTED_DEPTH,
        NESTED_BUDGET,
        &|name| name == CLAUDE_MD,
        &|name| SKIPPED_FOLDERS.contains(&name),
    )
    .into_iter()
    .filter(|file| *file != root_file)
    .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::item::{ItemType, ProblemKind};
    use crate::scan::sources::test_world::{World, path_text, slugs};

    #[test]
    fn without_a_project_nothing_is_found() {
        let world = World::new();
        world.write("CLAUDE.md", "Hello");

        assert_eq!(scan(&world.target(None)), Scan::default());
    }

    #[test]
    fn claude_md_files_are_listed_parents_first_then_the_project_then_nested_ones() {
        let world = World::new();
        let parent = world.write("work/CLAUDE.md", "Parent");
        world.write("work/app/CLAUDE.md", "Root");
        world.write("work/app/.claude/CLAUDE.md", "Dot");
        world.write("work/app/pkg/CLAUDE.md", "Nested");

        let found = scan(&world.target(Some("work/app")));

        assert_eq!(
            slugs(&found, ItemType::ClaudeMd),
            vec![
                path_text(&parent).as_str(),
                "CLAUDE.md",
                ".claude/CLAUDE.md",
                "pkg/CLAUDE.md"
            ]
        );
    }

    #[test]
    fn a_parent_folders_claude_md_is_named_after_its_folder_and_the_projects_own_are_named_like_their_slug()
     {
        let world = World::new();
        let parent = world.write("work/CLAUDE.md", "Parent");
        world.write("work/app/CLAUDE.md", "Root");
        world.write("work/app/.claude/CLAUDE.md", "Dot");
        world.write("work/app/pkg/CLAUDE.md", "Nested");

        let found = scan(&world.target(Some("work/app")));

        let names: Vec<(&str, &str)> = found
            .items
            .iter()
            .filter(|item| item.item_type == ItemType::ClaudeMd)
            .map(|item| (item.name.as_str(), item.slug.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("CLAUDE.md in work", path_text(&parent).as_str()),
                ("CLAUDE.md", "CLAUDE.md"),
                (".claude/CLAUDE.md", ".claude/CLAUDE.md"),
                ("pkg/CLAUDE.md", "pkg/CLAUDE.md"),
            ]
        );
    }

    #[test]
    fn a_parent_folders_claude_md_under_the_home_is_named_with_a_tilde() {
        let world = World::new();
        world.write("home/Projects/CLAUDE.md", "Parent");
        world.write("home/Projects/app/CLAUDE.md", "Root");

        let found = scan(&world.target(Some("home/Projects/app")));

        assert_eq!(
            slugs(&found, ItemType::ClaudeMd),
            vec!["~/Projects/CLAUDE.md", "CLAUDE.md"]
        );
    }

    #[test]
    fn the_search_for_parent_claude_mds_stops_at_the_world_root() {
        let world = World::new();
        world.write("CLAUDE.md", "Above the world");

        let found = scan(&world.target(Some("work/app")));

        assert!(slugs(&found, ItemType::ClaudeMd).is_empty());
    }

    #[test]
    fn nested_claude_mds_in_dependency_build_and_hidden_folders_are_skipped() {
        let world = World::new();
        world.write("app/docs/CLAUDE.md", "Docs");
        for folder in ["node_modules/dep", "target", "vendor/lib", ".cache/tool"] {
            world.write(&format!("app/{folder}/CLAUDE.md"), "Skipped");
        }

        let found = scan(&world.target(Some("app")));

        assert_eq!(slugs(&found, ItemType::ClaudeMd), vec!["docs/CLAUDE.md"]);
    }

    #[test]
    fn a_broken_mcp_json_is_an_invalid_json_problem() {
        let world = World::new();
        let mcp = world.write("app/.mcp.json", "[1, 2]");

        let found = scan(&world.target(Some("app")));

        assert!(slugs(&found, ItemType::McpServer).is_empty());
        assert_eq!(found.problems.len(), 1);
        assert_eq!(found.problems[0].kind, ProblemKind::InvalidJson);
        assert_eq!(found.problems[0].path, Some(mcp));
    }

    #[test]
    fn mcp_json_servers_turned_down_in_the_global_config_are_left_out() {
        let world = World::new();
        let project = path_text(&world.path("app"));
        world.write_json(
            "app/.mcp.json",
            &json!({ "mcpServers": {
                "notes-index": { "command": "node", "args": ["tools/notes-index.js"] },
                "scratch": { "command": "scratch-mcp" }
            } }),
        );
        world.write_json(
            "home/.claude.json",
            &json!({ "projects": { (project): { "disabledMcpjsonServers": ["scratch"] } } }),
        );

        let found = scan(&world.target(Some("app")));

        assert_eq!(slugs(&found, ItemType::McpServer), vec!["notes-index"]);
        assert!(found.problems.is_empty());
    }

    #[test]
    fn a_broken_global_config_is_left_for_the_user_source_to_report() {
        let world = World::new();
        world.write("home/.claude.json", "{ not json");
        world.write_json(
            "app/.mcp.json",
            &json!({ "mcpServers": { "notes-index": { "command": "node" } } }),
        );

        let found = scan(&world.target(Some("app")));

        assert_eq!(slugs(&found, ItemType::McpServer), vec!["notes-index"]);
        assert!(found.problems.is_empty());
    }
}
