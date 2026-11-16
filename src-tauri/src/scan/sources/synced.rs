//! Synced: skills and plugins from the claude.ai account, including ones the organization shares. Claude Code
//! keeps them in the profile, grouped in one folder per origin: `skills/synced/<origin>/<skill>/SKILL.md` with a
//! `manifest.json` naming where each skill came from, and `plugins/synced/<origin>/<plugin>/`.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::claude_paths::PluginPaths;
use crate::scan::claude_dir::{self, Origin};
use crate::scan::files::{json_quietly, subfolders};
use crate::scan::item::Source;
use crate::scan::sources::plugins::scan_plugin;
use crate::scan::{Scan, Target};

const MANIFEST: &str = "manifest.json";
const DEFAULT_ORIGIN: &str = "Your Claude account";

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let source = Source::Synced;
    let home = target.paths.home();
    let origin = Origin {
        source: &source,
        home,
        namespace: None,
    };
    for (_, bucket) in subfolders(&target.profile.synced_skills_dir()) {
        let origins = skill_origins(&bucket);
        let first = scan.items.len();
        claude_dir::skills(&mut scan, &origin, &bucket);
        for item in &mut scan.items[first..] {
            let from = origins
                .get(&item.slug)
                .map_or(DEFAULT_ORIGIN, String::as_str);
            item.origin = Some(from.to_string());
        }
    }
    for (_, bucket) in subfolders(&target.profile.synced_plugins_dir()) {
        for (folder, root) in subfolders(&bucket) {
            let plugin = PluginPaths::new(&root);
            if !plugin.manifest().is_file() {
                continue;
            }
            scan_plugin(
                &mut scan,
                &source,
                home,
                &plugin,
                folder_plugin_name(&folder),
            );
        }
    }
    scan
}

/// Each skill's origin by skill name, from the folder's manifest: `source: "team-tools"` → "Team tools".
fn skill_origins(bucket: &Path) -> HashMap<String, String> {
    let Some(manifest) = json_quietly(&bucket.join(MANIFEST)) else {
        return HashMap::new();
    };
    let Some(skills) = manifest.get("skills").and_then(Value::as_array) else {
        return HashMap::new();
    };
    skills
        .iter()
        .filter_map(|skill| {
            let name = ["name", "skillId"]
                .iter()
                .find_map(|key| skill.get(key).and_then(Value::as_str))?;
            let source = skill.get("source").and_then(Value::as_str)?;
            Some((name.to_string(), origin_label(source)))
        })
        .collect()
}

/// Synced plugin folders are named `<plugin>~<id>`.
fn folder_plugin_name(folder: &str) -> &str {
    folder.split('~').next().unwrap_or(folder)
}

fn origin_label(source: &str) -> String {
    let words = source.replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::item::ItemType;
    use crate::scan::sources::test_world::{World, of_type, slugs};

    const SKILLS: &str = "home/.claude/skills/synced";
    const PLUGINS: &str = "home/.claude/plugins/synced";

    fn origins(scan: &Scan) -> Vec<(&str, Option<&str>)> {
        of_type(scan, ItemType::Skill)
            .into_iter()
            .map(|item| (item.slug.as_str(), item.origin.as_deref()))
            .collect()
    }

    #[test]
    fn a_synced_skill_takes_its_origin_from_the_manifest_of_its_folder() {
        let world = World::new();
        world.write_json(
            &format!("{SKILLS}/org/manifest.json"),
            &json!({ "skills": [
                { "name": "deploy-guide", "source": "team-tools" },
                { "skillId": "brand-voice", "source": "design_team" }
            ] }),
        );
        for skill in ["brand-voice", "deploy-guide", "plain"] {
            world.write(&format!("{SKILLS}/org/{skill}/SKILL.md"), "Body");
        }

        let found = scan(&world.target(None));

        assert_eq!(
            origins(&found),
            vec![
                ("brand-voice", Some("Design team")),
                ("deploy-guide", Some("Team tools")),
                ("plain", Some("Your Claude account")),
            ]
        );
        assert!(
            found
                .items
                .iter()
                .all(|item| item.source == Source::Synced && item.read_only)
        );
    }

    #[test]
    fn a_broken_manifest_leaves_every_skill_with_the_account_as_origin() {
        let world = World::new();
        world.write(&format!("{SKILLS}/org/manifest.json"), "{ not json");
        world.write(&format!("{SKILLS}/org/deploy-guide/SKILL.md"), "Body");

        let found = scan(&world.target(None));

        assert_eq!(
            origins(&found),
            vec![("deploy-guide", Some("Your Claude account"))]
        );
        assert!(found.problems.is_empty());
    }

    #[test]
    fn a_synced_plugin_brings_namespaced_synced_items() {
        let world = World::new();
        world.write(
            &format!("{PLUGINS}/org/brand-kit/.claude-plugin/plugin.json"),
            r#"{"name":"brand-kit"}"#,
        );
        world.write(
            &format!("{PLUGINS}/org/brand-kit/skills/logo/SKILL.md"),
            "Body",
        );

        let found = scan(&world.target(None));

        let skills = of_type(&found, ItemType::Skill);
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].slug, "brand-kit:logo");
        assert_eq!(skills[0].source, Source::Synced);
    }

    #[test]
    fn a_synced_plugin_without_a_name_is_named_after_its_folder_up_to_the_tilde() {
        let world = World::new();
        world.write(
            &format!("{PLUGINS}/org/sidekick~4f2a/.claude-plugin/plugin.json"),
            "{}",
        );
        world.write(
            &format!("{PLUGINS}/org/sidekick~4f2a/skills/helper/SKILL.md"),
            "Body",
        );

        let found = scan(&world.target(None));

        assert_eq!(slugs(&found, ItemType::Skill), vec!["sidekick:helper"]);
    }

    #[test]
    fn a_plugin_folder_without_a_manifest_is_skipped() {
        let world = World::new();
        world.write(
            &format!("{PLUGINS}/org/loose/skills/helper/SKILL.md"),
            "Body",
        );

        assert_eq!(scan(&world.target(None)), Scan::default());
    }
}
