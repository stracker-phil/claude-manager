//! The item an operation starts from: the row's item, the files it takes along (a skill's whole folder), its own
//! name, and the folder below its type's folder it sits in. Links are followed only for a copy; a move refuses
//! them, so it never deletes files that live elsewhere.

use std::fs;
use std::path::{Path, PathBuf};

use super::names::MARKDOWN;
use super::places::{Place, Places};
use crate::claude_paths::ClaudePaths;
use crate::detail::DetailContext;
use crate::detail::file::item_of_file;
use crate::edits::writer::FINDER_FILE;
use crate::error::{AppError, AppResult};
use crate::scan::{Item, ItemType, type_info};

/// A skill folder moves along with at most this many files …
const MAX_FOLDER_FILES: usize = 500;
/// … and this many bytes.
const MAX_FOLDER_BYTES: u64 = 50 * 1024 * 1024;

/// The types the operations handle.
pub const MOVABLE_TYPES: [ItemType; 6] = [
    ItemType::Skill,
    ItemType::Agent,
    ItemType::Rule,
    ItemType::OutputStyle,
    ItemType::Command,
    ItemType::ClaudeMd,
];

pub struct SourceItem<'a> {
    pub item: &'a Item,
    /// The item's file (a skill's SKILL.md).
    pub file: PathBuf,
    /// A skill's folder.
    pub folder: Option<PathBuf>,
    /// Every file that goes along, the item's file first, each with its bytes.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// Where the owner keeps it; `None` for managed, synced and plugin items.
    pub place: Option<Place>,
    /// Its name without a plugin's namespace: `release-notes`, `typescript`.
    pub name: String,
    /// The folders between its type's folder and its file (`frontend` for `rules/frontend/react.md`).
    pub subfolder: PathBuf,
}

impl SourceItem<'_> {
    pub fn item_type(&self) -> ItemType {
        self.item.item_type
    }

    /// The item's file's text; `None` when it isn't UTF-8.
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.files[0].1).ok()
    }
}

/// The scanned item the row `id` stands for: an item id or the `file:` row of an item's file.
pub fn item_of_row<'a>(context: &DetailContext<'a>, id: &str) -> Option<&'a Item> {
    if let Some(item) = context.scan.items.iter().find(|item| item.id == id) {
        return Some(item);
    }
    let path = id.strip_prefix("file:")?;
    item_of_file(context, Path::new(path)).map(|(item, _)| item)
}

/// The item of the row `id` with its files; `follow_links` for a copy, which reads through links.
pub fn source_item<'a>(
    context: &DetailContext<'a>,
    places: &Places,
    id: &str,
    follow_links: bool,
) -> AppResult<SourceItem<'a>> {
    let item = item_of_row(context, id).ok_or_else(|| {
        AppError::Invalid(
            "Select a skill, agent, rule, output style, command or CLAUDE.md file".into(),
        )
    })?;
    if !MOVABLE_TYPES.contains(&item.item_type) {
        return Err(AppError::Invalid(format!(
            "{} can't be copied or moved; edit its file in Files mode",
            capitalized(type_info(item.item_type).noun_plural)
        )));
    }
    let file = item
        .path
        .clone()
        .ok_or_else(|| AppError::Invalid("It has no file".into()))?;
    let folder = (item.item_type == ItemType::Skill)
        .then(|| file.parent().map(Path::to_path_buf))
        .flatten();
    let files = match &folder {
        Some(folder) => folder_files(folder, &file, follow_links)?,
        None => vec![(file.clone(), read_file(&file, follow_links)?)],
    };
    let place = places.of_source(context.paths, &item.source);
    let subfolder = place
        .as_ref()
        .and_then(|place| place.type_dir(item.item_type))
        .and_then(|dir| {
            let top = folder.as_deref().unwrap_or(&file);
            top.parent()?.strip_prefix(dir).ok().map(Path::to_path_buf)
        })
        .unwrap_or_default();
    Ok(SourceItem {
        name: own_name(item, &file, folder.as_deref()),
        item,
        file,
        folder,
        files,
        place,
        subfolder,
    })
}

/// `hooks` → `Hooks`.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// The name the operations start from: a skill's folder name, a CLAUDE.md file's slug, else the file's name
/// without `.md`.
/// Never the declared `name`, which may say anything.
fn own_name(item: &Item, file: &Path, folder: Option<&Path>) -> String {
    let file_name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    match (item.item_type, folder) {
        (ItemType::ClaudeMd, _) => item.slug.clone(),
        (ItemType::Skill, Some(folder)) => file_name(folder),
        _ => {
            let name = file_name(file);
            name.strip_suffix(MARKDOWN)
                .map_or(name.clone(), str::to_string)
        }
    }
}

fn link_refused(path: &Path) -> AppError {
    AppError::Invalid(format!(
        "{} is a symbolic link; move it in Finder",
        path.display()
    ))
}

pub(super) fn read_file(path: &Path, follow_links: bool) -> AppResult<Vec<u8>> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| AppError::NotFound(format!("{} is gone: {e}", path.display())))?;
    if meta.is_symlink() && !follow_links {
        return Err(link_refused(path));
    }
    fs::read(path).map_err(|e| AppError::Io(format!("{}: {e}", path.display())))
}

/// Every file in `folder` (hidden ones too, Finder's left out), `first` before the others in name order.
pub(super) fn folder_files(
    folder: &Path,
    first: &Path,
    follow_links: bool,
) -> AppResult<Vec<(PathBuf, Vec<u8>)>> {
    if !follow_links && fs::symlink_metadata(folder).is_ok_and(|meta| meta.is_symlink()) {
        return Err(link_refused(folder));
    }
    let mut paths = Vec::new();
    collect(folder, follow_links, &mut paths)?;
    paths.sort();
    if let Some(at) = paths.iter().position(|path| path == first) {
        let path = paths.remove(at);
        paths.insert(0, path);
    }
    let mut total = 0;
    paths
        .into_iter()
        .map(|path| {
            let bytes = read_file(&path, follow_links)?;
            total += bytes.len() as u64;
            if total > MAX_FOLDER_BYTES {
                return Err(too_large(folder));
            }
            Ok((path, bytes))
        })
        .collect()
}

fn collect(dir: &Path, follow_links: bool, into: &mut Vec<PathBuf>) -> AppResult<()> {
    let entries = fs::read_dir(dir).map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
        let path = entry.path();
        if entry.file_name() == FINDER_FILE {
            continue;
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
        if meta.is_symlink() {
            // A copy reads a linked file; a linked folder is refused either way.
            if !follow_links || !fs::metadata(&path).is_ok_and(|target| target.is_file()) {
                return Err(link_refused(&path));
            }
            into.push(path);
        } else if meta.is_dir() {
            collect(&path, follow_links, into)?;
        } else if meta.is_file() {
            into.push(path);
        }
        if into.len() > MAX_FOLDER_FILES {
            return Err(too_large(dir));
        }
    }
    Ok(())
}

fn too_large(folder: &Path) -> AppError {
    AppError::Invalid(format!(
        "{} holds too many or too large files to move here; use Finder",
        folder.display()
    ))
}

/// The folders between the item and `type_dir`, nearest first: a skill's `folder` with its subfolders (those of
/// the `inner` files, deepest first), then the folders above it or above `file`. The ones a move may leave empty.
pub fn folders_left(
    folder: Option<&Path>,
    file: &Path,
    type_dir: &Path,
    inner: &[PathBuf],
) -> Vec<PathBuf> {
    let top = folder.unwrap_or(file);
    let mut folders: Vec<PathBuf> = Vec::new();
    if folder.is_some() {
        let mut subfolders: Vec<PathBuf> = inner
            .iter()
            .flat_map(|file| {
                file.ancestors()
                    .skip(1)
                    .take_while(|dir| *dir != top)
                    .map(Path::to_path_buf)
            })
            .collect();
        subfolders.sort_by(|a, b| {
            b.components()
                .count()
                .cmp(&a.components().count())
                .then_with(|| a.cmp(b))
        });
        subfolders.dedup();
        folders.extend(subfolders);
        folders.push(top.to_path_buf());
    }
    folders.extend(
        top.ancestors()
            .skip(1)
            .take_while(|dir| dir.starts_with(type_dir) && *dir != type_dir)
            .map(Path::to_path_buf),
    );
    folders
}

/// Whether the debug build reads the real files, so nothing may be written.
pub fn refuse_real(paths: &ClaudePaths) -> AppResult<()> {
    if paths.read_only() {
        return Err(AppError::ReadOnly(
            "The real Claude Code files are read-only in this build".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_file_directly_in_its_type_folder_leaves_no_folder_to_prune() {
        let left = folders_left(
            None,
            Path::new("/h/rules/style.md"),
            Path::new("/h/rules"),
            &[],
        );

        assert_eq!(left, paths(&[]));
    }

    #[test]
    fn the_subfolders_of_a_moved_file_are_listed_nearest_first_up_to_the_type_folder() {
        let left = folders_left(
            None,
            Path::new("/h/rules/a/b/deep.md"),
            Path::new("/h/rules"),
            &[],
        );

        assert_eq!(left, paths(&["/h/rules/a/b", "/h/rules/a"]));
    }

    #[test]
    fn a_skill_folder_lists_its_own_subfolders_deepest_first_then_itself() {
        let inner = paths(&[
            "/h/skills/x/SKILL.md",
            "/h/skills/x/ref/c.md",
            "/h/skills/x/scripts/a.sh",
            "/h/skills/x/scripts/deep/b.sh",
        ]);

        let left = folders_left(
            Some(Path::new("/h/skills/x")),
            Path::new("/h/skills/x/SKILL.md"),
            Path::new("/h/skills"),
            &inner,
        );

        assert_eq!(
            left,
            paths(&[
                "/h/skills/x/scripts/deep",
                "/h/skills/x/ref",
                "/h/skills/x/scripts",
                "/h/skills/x",
            ])
        );
    }

    #[test]
    fn a_skill_in_a_subfolder_of_the_skills_folder_lists_that_subfolder_last() {
        let inner = paths(&["/h/skills/team/x/SKILL.md"]);

        let left = folders_left(
            Some(Path::new("/h/skills/team/x")),
            Path::new("/h/skills/team/x/SKILL.md"),
            Path::new("/h/skills"),
            &inner,
        );

        assert_eq!(left, paths(&["/h/skills/team/x", "/h/skills/team"]));
    }

    #[test]
    fn a_path_outside_the_type_folder_leaves_nothing_to_prune() {
        for top in ["/h/rules-extra/x.md", "/elsewhere/x.md", "/h/x.md"] {
            let left = folders_left(None, Path::new(top), Path::new("/h/rules"), &[]);

            assert_eq!(left, paths(&[]), "{top}");
        }
    }
}
