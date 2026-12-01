//! Plugins: each installed plugin that applies to the target contributes its skills, agents, commands, output
//! styles, hooks and MCP servers, addressed as `plugin:item`, switched on or not (the environment keeps the items
//! of a plugin that is off from loading). Installed plugins are listed in the profile's
//! `plugins/installed_plugins.json`; `enabledPlugins` in the user, project and local settings switches them (the
//! last one that names a plugin wins; a plugin no settings name is on). Each one's facts go into `Scan::plugins`.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::plugin_info::{
    PluginInfo, PluginSwitch, manifest_text, marketplace_source, marketplace_sources,
};
use crate::claude_paths::PluginPaths;
use crate::scan::claude_dir::{self, Origin};
use crate::scan::files::json_quietly;
use crate::scan::item::Source;
use crate::scan::{Scan, Target, config};

/// An installed plugin that applies to the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledPlugin {
    /// `name@marketplace`.
    pub id: String,
    pub root: PathBuf,
    pub enabled: bool,
    /// The install's `scope` (`user`, `project`, `local`).
    pub scope: Option<String>,
    /// The install's `version`.
    pub version: Option<String>,
    /// The settings files that name it, in rising precedence.
    pub switches: Vec<PluginSwitch>,
}

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let marketplaces = marketplace_sources(&target.profile);
    for plugin in installed(&mut scan, target) {
        let (fallback, marketplace) = plugin.id.split_once('@').unwrap_or((&plugin.id, ""));
        let source = Source::Plugin {
            id: plugin.id.clone(),
        };
        let manifest = scan_plugin(
            &mut scan,
            &source,
            target.paths.home(),
            &PluginPaths::new(&plugin.root),
            fallback,
        );
        let info = PluginInfo {
            name: manifest_text(&manifest, "name").unwrap_or_else(|| fallback.to_string()),
            version: manifest_text(&manifest, "version").or(plugin.version),
            description: manifest_text(&manifest, "description"),
            marketplace_source: marketplace_source(&marketplaces, marketplace),
            marketplace: marketplace.to_string(),
            id: plugin.id,
            root: plugin.root,
            enabled: plugin.enabled,
            scope: plugin.scope,
            switches: plugin.switches,
        };
        scan.plugins.push(info);
    }
    scan
}

/// The plugins installed for the profile that apply to the target: user-scope installs, and project or local
/// installs made for the target's project. A broken `installed_plugins.json` is a problem.
pub fn installed(scan: &mut Scan, target: &Target) -> Vec<InstalledPlugin> {
    let Some(file) = scan.read_json(&target.profile.installed_plugins()) else {
        return Vec::new();
    };
    let Some(plugins) = file.get("plugins").and_then(Value::as_object) else {
        return Vec::new();
    };
    let project = target.project.as_ref().map(|project| project.root());
    let settings = enabled_settings(target);
    plugins
        .iter()
        .filter_map(|(id, installs)| {
            let (_, install) = install_for(installs, project)?;
            let root = PathBuf::from(install.get("installPath")?.as_str()?);
            let switches: Vec<PluginSwitch> = settings
                .iter()
                .filter_map(|(file, label, enabled)| {
                    Some(PluginSwitch {
                        file: file.clone(),
                        label: (*label).into(),
                        on: enabled.get(id)?.as_bool()?,
                    })
                })
                .collect();
            let text = |key: &str| install.get(key).and_then(Value::as_str).map(String::from);
            Some(InstalledPlugin {
                id: id.clone(),
                root,
                enabled: switches.last().is_none_or(|switch| switch.on),
                scope: text("scope"),
                version: text("version"),
                switches,
            })
        })
        .collect()
}

/// The install for `project`, else the one made for no project, with its position when `installs` is a list.
pub fn install_for<'a>(
    installs: &'a Value,
    project: Option<&Path>,
) -> Option<(Option<usize>, &'a Map<String, Value>)> {
    let installs: Vec<(Option<usize>, &Map<String, Value>)> = match installs {
        Value::Array(list) => list
            .iter()
            .enumerate()
            .filter_map(|(index, install)| Some((Some(index), install.as_object()?)))
            .collect(),
        Value::Object(single) => vec![(None, single)],
        _ => Vec::new(),
    };
    let project_of = |install: &Map<String, Value>| {
        install
            .get("projectPath")
            .and_then(Value::as_str)
            .map(PathBuf::from)
    };
    installs
        .iter()
        .find(|(_, install)| project_of(install).as_deref() == project)
        .or_else(|| {
            installs
                .iter()
                .find(|(_, install)| project_of(install).is_none())
        })
        .copied()
}

/// `enabledPlugins` of the user, project and local settings, in that order, with each file and its label. The
/// sources that own the files report broken ones.
fn enabled_settings(target: &Target) -> Vec<(PathBuf, &'static str, Map<String, Value>)> {
    let mut files = vec![(target.profile.settings(), "User settings")];
    if let Some(project) = &target.project {
        files.extend([
            (project.settings(), "Project settings"),
            (project.settings_local(), "Local settings"),
        ]);
    }
    files
        .into_iter()
        .filter_map(|(file, label)| {
            let enabled = json_quietly(&file)?
                .get("enabledPlugins")?
                .as_object()?
                .clone();
            Some((file, label, enabled))
        })
        .collect()
}

/// Everything a plugin folder brings, its items named after the manifest's `name` (else `fallback_name`); returns
/// the manifest.
pub(crate) fn scan_plugin(
    scan: &mut Scan,
    source: &Source,
    home: &Path,
    plugin: &PluginPaths,
    fallback_name: &str,
) -> Map<String, Value> {
    let manifest_path = plugin.manifest();
    let manifest = scan.read_json(&manifest_path).unwrap_or_default();
    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback_name)
        .to_string();
    let origin = Origin {
        source,
        home,
        namespace: Some(&name),
    };
    claude_dir::scan_items(scan, &origin, &plugin.item_dirs());

    let hooks_path = plugin.hooks_json();
    if let Some(hooks) = scan.read_json(&hooks_path) {
        let events = hooks.get("hooks").cloned().unwrap_or(Value::Object(hooks));
        config::hooks(scan, source, &hooks_path, &events);
    }
    if let Some(hooks) = manifest.get("hooks") {
        config::hooks(scan, source, &manifest_path, hooks);
    }
    let mcp_path = plugin.mcp_json();
    if let Some(mcp) = scan.read_json(&mcp_path) {
        let servers = mcp.get("mcpServers").cloned().unwrap_or(Value::Object(mcp));
        config::mcp_servers(scan, source, &mcp_path, &servers, &[]);
    }
    if let Some(servers) = manifest.get("mcpServers") {
        config::mcp_servers(scan, source, &manifest_path, servers, &[]);
    }
    manifest
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::scan::item::{ItemType, ProblemKind};
    use crate::scan::sources::test_world::{World, of_type, path_text, slugs};

    const ID: &str = "demo-plugin@example-tools";
    const INSTALLED: &str = "home/.claude/plugins/installed_plugins.json";

    fn write_installed(world: &World, plugins: Vec<(&str, Value)>) {
        let plugins: Map<String, Value> = plugins
            .into_iter()
            .map(|(id, installs)| (id.to_string(), installs))
            .collect();
        world.write_json(INSTALLED, &json!({ "plugins": plugins }));
    }

    fn user_install(root: &Path) -> Value {
        json!([{ "scope": "user", "installPath": path_text(root) }])
    }

    /// `ID` installed at `plugins-src/demo` with `files` (relative to the plugin) written there.
    fn world_with_plugin(files: &[(&str, Value)]) -> (World, PathBuf) {
        let world = World::new();
        let root = world.path("plugins-src/demo");
        write_installed(&world, vec![(ID, user_install(&root))]);
        for (file, content) in files {
            world.write_json(&format!("plugins-src/demo/{file}"), content);
        }
        (world, root)
    }

    fn skill(world: &World, plugin: &str, name: &str) {
        world.write(
            &format!("plugins-src/{plugin}/skills/{name}/SKILL.md"),
            "Body",
        );
    }

    #[test]
    fn plugins_that_are_off_are_scanned_and_their_state_is_recorded() {
        let world = World::new();
        for plugin in ["alpha", "beta"] {
            skill(&world, plugin, "helper");
        }
        write_installed(
            &world,
            vec![
                (
                    "alpha@example-tools",
                    user_install(&world.path("plugins-src/alpha")),
                ),
                (
                    "beta@example-tools",
                    user_install(&world.path("plugins-src/beta")),
                ),
            ],
        );
        world.write_json(
            "home/.claude/settings.json",
            &json!({ "enabledPlugins": { "beta@example-tools": false } }),
        );

        let found = scan(&world.target(None));

        assert_eq!(
            slugs(&found, ItemType::Skill),
            vec!["alpha:helper", "beta:helper"]
        );
        assert_eq!(
            of_type(&found, ItemType::Skill)[1].source,
            Source::Plugin {
                id: "beta@example-tools".into()
            }
        );
        assert_eq!(
            found
                .plugins
                .iter()
                .map(|plugin| (plugin.id.as_str(), plugin.enabled))
                .collect::<Vec<_>>(),
            vec![("alpha@example-tools", true), ("beta@example-tools", false)]
        );
    }

    #[test]
    fn a_plugin_is_described_by_its_manifest_its_install_and_its_marketplace() {
        let (world, root) = world_with_plugin(&[(
            ".claude-plugin/plugin.json",
            json!({
                "name": " Review Kit ",
                "version": "2.1.0",
                "description": "  Checks pull requests.  "
            }),
        )]);
        world.write_json(
            INSTALLED,
            &json!({ "plugins": { (ID): [{
                "scope": "project",
                "version": "1.0.0",
                "installPath": path_text(&root),
                "projectPath": path_text(&world.path("app"))
            }] } }),
        );
        world.write_json(
            "home/.claude/plugins/known_marketplaces.json",
            &json!({ "example-tools": { "source": { "source": "github", "repo": "example/tools" } } }),
        );

        let found = scan(&world.target(Some("app")));

        assert_eq!(
            found.plugins,
            vec![PluginInfo {
                id: ID.into(),
                name: "Review Kit".into(),
                root,
                enabled: true,
                version: Some("2.1.0".into()),
                description: Some("Checks pull requests.".into()),
                marketplace: "example-tools".into(),
                marketplace_source: Some("github.com/example/tools".into()),
                scope: Some("project".into()),
                switches: Vec::new(),
            }]
        );
    }

    #[test]
    fn a_plugin_without_a_manifest_takes_its_name_from_the_id_and_its_version_from_the_install() {
        let world = World::new();
        let root = world.path("plugins-src/demo");
        write_installed(
            &world,
            vec![(
                ID,
                json!([{ "scope": "user", "version": "0.3.0", "installPath": path_text(&root) }]),
            )],
        );

        let found = scan(&world.target(None));

        let plugin = &found.plugins[0];
        assert_eq!(plugin.name, "demo-plugin");
        assert_eq!(plugin.version.as_deref(), Some("0.3.0"));
        assert_eq!(plugin.description, None);
        assert_eq!(plugin.marketplace_source, None);
    }

    #[test]
    fn the_settings_files_that_name_a_plugin_are_listed_with_their_labels_in_rising_precedence() {
        let (world, _) = world_with_plugin(&[]);
        for (file, on) in [
            ("app/.claude/settings.local.json", true),
            ("home/.claude/settings.json", true),
            ("app/.claude/settings.json", false),
        ] {
            world.write_json(file, &json!({ "enabledPlugins": { (ID): on } }));
        }

        let found = scan(&world.target(Some("app")));

        let plugin = &found.plugins[0];
        assert_eq!(
            plugin
                .switches
                .iter()
                .map(|switch| (switch.label.as_str(), switch.on, switch.file.clone()))
                .collect::<Vec<_>>(),
            vec![
                (
                    "User settings",
                    true,
                    world.path("home/.claude/settings.json")
                ),
                (
                    "Project settings",
                    false,
                    world.path("app/.claude/settings.json")
                ),
                (
                    "Local settings",
                    true,
                    world.path("app/.claude/settings.local.json")
                ),
            ]
        );
        assert!(plugin.enabled);
    }

    #[test]
    fn the_last_settings_file_naming_a_plugin_decides_and_an_unnamed_plugin_is_on() {
        for (user, project, local, expected) in [
            (None, None, None, true),
            (Some(false), None, None, false),
            (Some(true), Some(false), None, false),
            (Some(false), Some(true), None, true),
            (Some(true), None, Some(false), false),
            (Some(false), Some(false), Some(true), true),
        ] {
            let (world, _) = world_with_plugin(&[]);
            for (file, switch) in [
                ("home/.claude/settings.json", user),
                ("app/.claude/settings.json", project),
                ("app/.claude/settings.local.json", local),
            ] {
                if let Some(on) = switch {
                    world.write_json(file, &json!({ "enabledPlugins": { (ID): on } }));
                }
            }

            let mut scan = Scan::default();
            let plugins = installed(&mut scan, &world.target(Some("app")));

            assert_eq!(
                plugins
                    .iter()
                    .map(|plugin| plugin.enabled)
                    .collect::<Vec<_>>(),
                vec![expected],
                "{user:?} {project:?} {local:?}"
            );
        }
    }

    #[test]
    fn a_project_install_is_used_for_its_project_and_other_projects_installs_are_ignored() {
        let world = World::new();
        let (user, mine, theirs) = (
            world.path("plugins-src/user"),
            world.path("plugins-src/mine"),
            world.path("plugins-src/theirs"),
        );
        write_installed(
            &world,
            vec![
                (
                    "shared@example-tools",
                    json!([
                        { "scope": "user", "installPath": path_text(&user) },
                        {
                            "scope": "project",
                            "projectPath": path_text(&world.path("app")),
                            "installPath": path_text(&mine)
                        }
                    ]),
                ),
                (
                    "other-only@example-tools",
                    json!([{
                        "scope": "project",
                        "projectPath": path_text(&world.path("other")),
                        "installPath": path_text(&theirs)
                    }]),
                ),
            ],
        );

        for (project, expected) in [
            (Some("app"), vec![("shared@example-tools", mine.clone())]),
            (None, vec![("shared@example-tools", user.clone())]),
            (
                Some("other"),
                vec![
                    ("shared@example-tools", user.clone()),
                    ("other-only@example-tools", theirs.clone()),
                ],
            ),
        ] {
            let mut scan = Scan::default();
            let plugins = installed(&mut scan, &world.target(project));

            assert_eq!(
                plugins
                    .iter()
                    .map(|plugin| (plugin.id.as_str(), plugin.root.clone()))
                    .collect::<Vec<_>>(),
                expected,
                "{project:?}"
            );
        }
    }

    #[test]
    fn the_install_for_a_project_is_chosen_with_its_position_in_the_list() {
        let installs = json!([
            { "scope": "user", "installPath": "/w/user" },
            { "scope": "project", "projectPath": "/w/other", "installPath": "/w/theirs" },
            { "scope": "project", "projectPath": "/w/app", "installPath": "/w/mine" }
        ]);

        for (project, expected) in [
            (Some("/w/app"), Some((Some(2), "/w/mine"))),
            (Some("/w/other"), Some((Some(1), "/w/theirs"))),
            (Some("/w/unknown"), Some((Some(0), "/w/user"))),
            (None, Some((Some(0), "/w/user"))),
        ] {
            let chosen = install_for(&installs, project.map(Path::new)).map(|(index, install)| {
                (index, install["installPath"].as_str().unwrap().to_string())
            });

            assert_eq!(
                chosen,
                expected.map(|(index, path)| (index, path.to_string())),
                "{project:?}"
            );
        }
    }

    #[test]
    fn a_single_object_install_has_no_position_and_other_shapes_have_no_install() {
        let single = json!({ "installPath": "/w/one" });
        let only_other_project = json!([
            { "projectPath": "/w/other", "installPath": "/w/theirs" }
        ]);

        let (index, install) = install_for(&single, Some(Path::new("/w/app"))).unwrap();

        assert_eq!(index, None);
        assert_eq!(install["installPath"], "/w/one");
        assert!(install_for(&only_other_project, Some(Path::new("/w/app"))).is_none());
        assert!(install_for(&json!("nope"), None).is_none());
        assert!(install_for(&json!([]), None).is_none());
    }

    #[test]
    fn an_install_written_as_a_single_object_counts() {
        let world = World::new();
        let root = world.path("plugins-src/demo");
        write_installed(
            &world,
            vec![(ID, json!({ "installPath": path_text(&root) }))],
        );

        let mut scan = Scan::default();
        let plugins = installed(&mut scan, &world.target(None));

        assert_eq!(
            plugins,
            vec![InstalledPlugin {
                id: ID.into(),
                root,
                enabled: true,
                scope: None,
                version: None,
                switches: Vec::new(),
            }]
        );
    }

    #[test]
    fn a_plugin_brings_hooks_and_servers_from_each_file_that_can_hold_them() {
        let stop = json!({ "Stop": [{ "hooks": [{ "type": "command", "command": "say done" }] }] });
        let db = json!({ "db": { "command": "db-mcp" } });
        let cases = [
            (
                "hooks wrapped",
                ("hooks/hooks.json", json!({ "hooks": stop.clone() })),
                (ItemType::Hook, "Stop", "say done"),
            ),
            (
                "hooks unwrapped",
                ("hooks/hooks.json", stop),
                (ItemType::Hook, "Stop", "say done"),
            ),
            (
                "manifest hooks",
                (
                    ".claude-plugin/plugin.json",
                    json!({ "name": "demo", "hooks": { "PreToolUse": [
                        { "matcher": "Bash", "hooks": [{ "command": "lint.sh" }] }
                    ] } }),
                ),
                (ItemType::Hook, "PreToolUse", "lint.sh"),
            ),
            (
                "servers wrapped",
                (".mcp.json", json!({ "mcpServers": db.clone() })),
                (ItemType::McpServer, "db", "db-mcp"),
            ),
            (
                "servers unwrapped",
                (".mcp.json", db),
                (ItemType::McpServer, "db", "db-mcp"),
            ),
            (
                "manifest servers",
                (
                    ".claude-plugin/plugin.json",
                    json!({ "mcpServers": { "api": { "url": "https://api.example.com/mcp" } } }),
                ),
                (ItemType::McpServer, "api", "https://api.example.com/mcp"),
            ),
        ];
        for (label, (file, content), (item_type, slug, description)) in cases {
            let (world, root) = world_with_plugin(&[(file, content)]);

            let found = scan(&world.target(None));

            assert_eq!(found.items.len(), 1, "{label}");
            let item = &found.items[0];
            assert_eq!(item.item_type, item_type, "{label}");
            assert_eq!(item.slug, slug, "{label}");
            assert_eq!(item.description, description, "{label}");
            assert_eq!(item.path, Some(root.join(file)), "{label}");
            assert_eq!(item.source, Source::Plugin { id: ID.into() }, "{label}");
            assert!(item.read_only, "{label}");
        }
    }

    #[test]
    fn items_are_named_after_the_manifest_else_the_id_before_the_marketplace() {
        for (manifest, expected) in [
            (None, "demo-plugin:pr-checklist"),
            (Some(json!({})), "demo-plugin:pr-checklist"),
            (Some(json!({ "name": "" })), "demo-plugin:pr-checklist"),
            (Some(json!({ "name": "kit" })), "kit:pr-checklist"),
        ] {
            let files: Vec<(&str, Value)> = manifest
                .into_iter()
                .map(|manifest| (".claude-plugin/plugin.json", manifest))
                .collect();
            let (world, _) = world_with_plugin(&files);
            skill(&world, "demo", "pr-checklist");

            let found = scan(&world.target(None));

            assert_eq!(slugs(&found, ItemType::Skill), vec![expected]);
        }
    }

    #[test]
    fn a_broken_installed_plugins_file_is_one_problem_and_no_items() {
        let world = World::new();
        let file = world.write(INSTALLED, "{ not json");

        let found = scan(&world.target(None));

        assert!(found.items.is_empty());
        assert_eq!(found.problems.len(), 1);
        assert_eq!(found.problems[0].kind, ProblemKind::InvalidJson);
        assert_eq!(found.problems[0].path, Some(file));
    }
}
