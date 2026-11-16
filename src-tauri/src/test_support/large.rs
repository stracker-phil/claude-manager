//! A generated large environment for performance tests: hundreds of skills, rules, agents and commands in the
//! profile and a project, deep and wide imports, many nested CLAUDE.md files, memory notes and a plugin. All
//! names and texts are made up.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::claude_paths::ClaudePaths;
use crate::scan::Target;

const PLUGIN_ID: &str = "bulk-kit@example-tools";

/// How much of everything to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// In the profile and again in the project.
    pub skills: usize,
    /// In the profile and again in the project.
    pub rules: usize,
    pub agents: usize,
    pub commands: usize,
    /// Subfolders of the project with their own CLAUDE.md.
    pub nested_claude_mds: usize,
    /// Links in the import chain after `chain-0.md`; at 3 its last leaves sit `MAX_IMPORT_HOPS` deep.
    pub import_depth: usize,
    pub memory_notes: usize,
    pub plugin_skills: usize,
}

impl Size {
    pub const LARGE: Size = Size {
        skills: 400,
        rules: 200,
        agents: 150,
        commands: 100,
        nested_claude_mds: 150,
        import_depth: 3,
        memory_notes: 80,
        plugin_skills: 100,
    };
}

/// Leaf imports of each file in the import chain.
pub const IMPORT_FAN_OUT: usize = 3;

/// A generated environment under a root folder.
#[derive(Debug, Clone)]
pub struct LargeWorld {
    pub paths: ClaudePaths,
    pub project: PathBuf,
    pub size: Size,
}

impl LargeWorld {
    /// The default profile in the project.
    pub fn target(&self) -> Target {
        Target {
            paths: self.paths.clone(),
            profile: self.paths.default_profile(),
            project: Some(self.paths.project(&self.project)),
        }
    }
}

/// Writes an environment of `size` under `root` (a world with `home/` and `managed/`).
pub fn generate(root: &Path, size: Size) -> io::Result<LargeWorld> {
    let paths = ClaudePaths::in_world(root);
    let project = root.join("projects").join("bulk-app");
    let world = LargeWorld {
        paths,
        project,
        size,
    };
    profile_files(&world)?;
    project_files(&world)?;
    memory_notes(&world)?;
    plugin(&world, size)?;
    Ok(world)
}

/// The profile's CLAUDE.md, settings and items.
fn profile_files(world: &LargeWorld) -> io::Result<()> {
    let profile = world.paths.default_profile();
    write(
        &profile.claude_md(),
        "# Defaults\n\n- Keep answers short.\n",
    )?;
    write(
        &profile.settings(),
        &json!({ "model": "sonnet", "enabledPlugins": { PLUGIN_ID: true } }).to_string(),
    )?;
    items(&profile.item_dirs(), "user", world.size)?;
    agents(&profile.agents_dir(), world.size.agents)?;
    commands(&profile.commands_dir(), world.size.commands)
}

/// The project's CLAUDE.md with its import chain, items, nested CLAUDE.md files and `.mcp.json`.
fn project_files(world: &LargeWorld) -> io::Result<()> {
    let project_paths = world.paths.project(&world.project);
    write(
        &project_paths.claude_md(),
        "# Bulk app\n\n@docs/chain-0.md\n\n- Run the tests before every commit.\n",
    )?;
    import_chain(&world.project.join("docs"), world.size.import_depth)?;
    items(&project_paths.item_dirs(), "project", world.size)?;
    for index in 0..world.size.nested_claude_mds {
        write(
            &world
                .project
                .join(format!("packages/package-{index}/CLAUDE.md")),
            &format!("# Package {index}\n\n- Exports one module.\n"),
        )?;
    }
    write(
        &project_paths.mcp_json(),
        &json!({ "mcpServers": { "bulk-db": { "command": "npx", "args": ["-y", "@example/db-mcp"] } } })
            .to_string(),
    )
}

/// The project's memory index and notes.
fn memory_notes(world: &LargeWorld) -> io::Result<()> {
    let memory = world.paths.default_profile().memory_dir(&world.project);
    let count = world.size.memory_notes;
    let index: String = (0..count)
        .map(|n| format!("- [Note {n}](note-{n}.md): a fact about the project\n"))
        .collect();
    write(&memory.join("MEMORY.md"), &index)?;
    for index in 0..count {
        write(
            &memory.join(format!("note-{index}.md")),
            &markdown(&format!("Note {index}"), "A fact about the project", 4),
        )?;
    }
    Ok(())
}

/// Skills (each with two extra files) and rules (every third one with `paths`).
fn items(dirs: &crate::claude_paths::ItemDirs, prefix: &str, size: Size) -> io::Result<()> {
    for index in 0..size.skills {
        let folder = dirs.skills.join(format!("{prefix}-skill-{index}"));
        write(
            &folder.join("SKILL.md"),
            &markdown(
                &format!("{prefix}-skill-{index}"),
                "Drafts a document from the notes the user points to.",
                40,
            ),
        )?;
        write(&folder.join("template.md"), "## Outline\n")?;
        write(&folder.join("scripts/run.sh"), "#!/bin/sh\necho run\n")?;
    }
    for index in 0..size.rules {
        let paths = if index % 3 == 0 {
            "---\npaths:\n  - \"src/**/*.ts\"\n---\n\n"
        } else {
            ""
        };
        write(
            &dirs
                .rules
                .join(format!("area-{}/rule-{index}.md", index % 8)),
            &format!("{paths}# Rule {index}\n\n- Follow the house style.\n"),
        )?;
    }
    Ok(())
}

fn agents(dir: &Path, count: usize) -> io::Result<()> {
    for index in 0..count {
        write(
            &dir.join(format!("agent-{index}.md")),
            &markdown(
                &format!("agent-{index}"),
                "Reviews one area of the code base.",
                20,
            ),
        )?;
    }
    Ok(())
}

/// Commands spread over ten group folders.
fn commands(dir: &Path, count: usize) -> io::Result<()> {
    for index in 0..count {
        write(
            &dir.join(format!("group-{}/command-{index}.md", index % 10)),
            &markdown_without_name("Runs a routine task for the current branch.", 5),
        )?;
    }
    Ok(())
}

/// `chain-0.md` → `chain-1.md` → … `depth` hops deep, each also importing `IMPORT_FAN_OUT` leaves.
fn import_chain(dir: &Path, depth: usize) -> io::Result<()> {
    for level in 0..=depth {
        let leaves: String = (0..IMPORT_FAN_OUT)
            .map(|leaf| format!("@leaf-{level}-{leaf}.md\n"))
            .collect();
        let next = if level < depth {
            format!("@chain-{}.md\n", level + 1)
        } else {
            String::new()
        };
        write(
            &dir.join(format!("chain-{level}.md")),
            &format!("# Part {level}\n\n{leaves}{next}"),
        )?;
        for leaf in 0..IMPORT_FAN_OUT {
            write(
                &dir.join(format!("leaf-{level}-{leaf}.md")),
                &format!("Detail {level}.{leaf}\n"),
            )?;
        }
    }
    Ok(())
}

fn plugin(world: &LargeWorld, size: Size) -> io::Result<()> {
    let profile = world.paths.default_profile();
    let root = profile
        .plugins_dir()
        .join("cache/example-tools/bulk-kit/1.0.0");
    write(
        &root.join(".claude-plugin/plugin.json"),
        &json!({ "name": "bulk-kit", "version": "1.0.0" }).to_string(),
    )?;
    for index in 0..size.plugin_skills {
        write(
            &root.join(format!("skills/kit-skill-{index}/SKILL.md")),
            &markdown(
                &format!("kit-skill-{index}"),
                "Checks one item of a release checklist.",
                10,
            ),
        )?;
    }
    write(
        &profile.installed_plugins(),
        &json!({
            "version": 2,
            "plugins": { PLUGIN_ID: [{ "scope": "user", "installPath": root.to_string_lossy() }] }
        })
        .to_string(),
    )
}

fn markdown(name: &str, description: &str, body_lines: usize) -> String {
    format!(
        "---\nname: {name}\ndescription: {description}\n---\n\n{}",
        body(body_lines)
    )
}

fn markdown_without_name(description: &str, body_lines: usize) -> String {
    format!(
        "---\ndescription: {description}\n---\n\n{}",
        body(body_lines)
    )
}

fn body(lines: usize) -> String {
    (0..lines)
        .map(|n| format!("{}. Do step {n} and note the result.\n", n + 1))
        .collect()
}

fn write(path: &Path, content: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, content)
}
