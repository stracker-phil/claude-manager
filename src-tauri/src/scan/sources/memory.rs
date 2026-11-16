//! Memory: the notes Claude keeps for the project in the profile (`projects/<encoded>/memory/`). The index,
//! `MEMORY.md`, loads in every session (its first `MEMORY_INDEX_LINES` lines); Claude reads the other notes when
//! they're relevant.

use std::path::Path;

use crate::scan::claude_dir::{Origin, markdown_item};
use crate::scan::files::{is_markdown, modified_ms, relative_slug, walk};
use crate::scan::item::{ItemType, Source};
use crate::scan::{Scan, Target, frontmatter, imports};

/// Claude Code loads only this many lines of the memory index.
pub const MEMORY_INDEX_LINES: usize = 200;

const INDEX: &str = "MEMORY.md";
const INDEX_NAME: &str = "Memory index";
const NOTES_DEPTH: usize = 2;

pub fn scan(target: &Target) -> Scan {
    let mut scan = Scan::default();
    let Some(project) = &target.project else {
        return scan;
    };
    let source = Source::Memory;
    let origin = Origin {
        source: &source,
        home: target.paths.home(),
        namespace: None,
    };
    let dir = target.profile.memory_dir(project.root());
    let index = dir.join(INDEX);
    note(&mut scan, &origin, &dir, &index);
    for file in walk(&dir, NOTES_DEPTH, &is_markdown) {
        if file != index {
            note(&mut scan, &origin, &dir, &file);
        }
    }
    scan
}

fn note(scan: &mut Scan, origin: &Origin, dir: &Path, file: &Path) {
    let slug = relative_slug(dir, file);
    let Some(mut item) = markdown_item(scan, origin, ItemType::MemoryNote, file, |_| slug.clone())
    else {
        return;
    };
    let declared = frontmatter::text(&item.fields, "name");
    if slug == INDEX {
        item.name = INDEX_NAME.into();
    } else if !declared.is_empty() {
        item.name = declared;
    }
    item.modified = modified_ms(file);
    item.imports = imports::resolve(file, &item.body, origin.home, &item.id, scan);
    scan.items.push(item);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::item::ImportState;
    use crate::scan::sources::test_world::{World, slugs};

    /// The memory folder of the project in `app`, relative to the world.
    fn memory(world: &World) -> String {
        let target = world.target(Some("app"));
        let project = target.project.as_ref().expect("a project");
        let dir = target.profile.memory_dir(project.root());
        dir.strip_prefix(world.path(""))
            .expect("inside the world")
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn claude_code_loads_the_first_200_lines_of_the_index() {
        assert_eq!(MEMORY_INDEX_LINES, 200);
    }

    #[test]
    fn notes_are_found_two_folders_deep_with_the_index_first() {
        let world = World::new();
        let dir = memory(&world);
        for note in [
            "MEMORY.md",
            "topic.md",
            "a/deep.md",
            "a/b/deeper.md",
            "a/b/c/too-deep.md",
        ] {
            world.write(&format!("{dir}/{note}"), "Note");
        }

        let found = scan(&world.target(Some("app")));

        assert_eq!(
            slugs(&found, ItemType::MemoryNote),
            vec!["MEMORY.md", "a/b/deeper.md", "a/deep.md", "topic.md"]
        );
        assert!(found.items.iter().all(|item| item.source == Source::Memory));
    }

    #[test]
    fn the_index_is_named_memory_index_and_a_note_may_name_itself() {
        let world = World::new();
        let dir = memory(&world);
        world.write(&format!("{dir}/MEMORY.md"), "- [Deploy](deploy.md)");
        world.write(
            &format!("{dir}/deploy.md"),
            "---\nname: Deploy checklist\n---\nSteps",
        );
        world.write(&format!("{dir}/old-notes.md"), "Plain");

        let found = scan(&world.target(Some("app")));

        assert_eq!(
            found
                .items
                .iter()
                .map(|item| (item.slug.as_str(), item.name.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("MEMORY.md", "Memory index"),
                ("deploy.md", "Deploy checklist"),
                ("old-notes.md", "Old notes"),
            ]
        );
        assert!(found.items.iter().all(|item| item.modified.is_some()));
    }

    #[test]
    fn notes_resolve_imports_from_the_home_folder() {
        let world = World::new();
        let dir = memory(&world);
        world.write(&format!("{dir}/prefs.md"), "Use @~/prefs/editor.md.");
        world.write("home/prefs/editor.md", "Tabs");

        let found = scan(&world.target(Some("app")));

        let imports = &found.items[0].imports;
        assert_eq!(imports.len(), 1);
        assert_eq!(imports[0].reference, "~/prefs/editor.md");
        assert_eq!(imports[0].state, ImportState::Loaded);
        assert_eq!(imports[0].text, "Tabs");
    }

    #[test]
    fn without_a_project_or_a_memory_folder_nothing_is_found() {
        let world = World::new();

        assert_eq!(scan(&world.target(None)), Scan::default());
        assert_eq!(scan(&world.target(Some("app"))), Scan::default());
    }
}
