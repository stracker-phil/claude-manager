//! Where a transfer lands and what blocks it: the place, the name (a new one checked like New Item's, a kept one
//! taken from the item's own folder or file), the target inside the place, and what to know before it goes.

use std::path::{Path, PathBuf};

use super::rewrite::{UNPARSED, parses_as_skill};
use super::{Operation, TransferRequest};
use crate::edits::ops::names::{MARKDOWN, bare, file_name_error, file_of, item_name_error};
use crate::edits::ops::places::{Place, not_taken, outside};
use crate::edits::ops::source::SourceItem;
use crate::edits::ops::{OperationCheck, OpsContext, same_name_elsewhere};
use crate::scan::ItemType;
use crate::scan::imports::find_imports;

/// What a moved or copied CLAUDE.md file or rule says when its relative imports break.
const IMPORTS_BREAK: &str = "Its relative imports won't resolve from the new place";

/// Where the operation's files land.
pub struct TargetFiles {
    /// The item's file.
    pub file: PathBuf,
    /// A skill's folder.
    pub folder: Option<PathBuf>,
}

impl TargetFiles {
    /// What must not exist yet: the skill's folder, else the file.
    pub fn top(&self) -> &Path {
        self.folder.as_deref().unwrap_or(&self.file)
    }
}

/// The files an item of `item_type` named `name` takes in `place`, in the source's subfolder when `keep_folder`.
pub fn target_of(
    place: &Place,
    source: &SourceItem,
    item_type: ItemType,
    name: &str,
    keep_folder: bool,
) -> Option<TargetFiles> {
    if item_type == ItemType::ClaudeMd {
        return place
            .claude_md()
            .map(|file| TargetFiles { file, folder: None });
    }
    let mut dir = place.type_dir(item_type)?;
    if keep_folder && item_type != ItemType::Skill {
        dir = dir.join(&source.subfolder);
    }
    let file = dir.join(file_of(item_type, name));
    let folder = (item_type == ItemType::Skill).then(|| dir.join(name));
    Some(TargetFiles { file, folder })
}

pub struct Evaluation {
    pub place: Option<Place>,
    pub item_type: ItemType,
    pub name: String,
    pub target: Option<TargetFiles>,
    pub check: OperationCheck,
}

pub fn evaluate(
    context: &OpsContext,
    request: &TransferRequest,
    source: &SourceItem,
) -> Evaluation {
    let operation = request.operation;
    let mut check = OperationCheck::default();
    let item_type = match operation {
        Operation::Convert => ItemType::Skill,
        _ => source.item_type(),
    };
    let place = chosen_place(context, request, source, item_type, &mut check);
    let names_it = operation != Operation::Move && item_type != ItemType::ClaudeMd;
    let name = if names_it {
        bare(item_type, &request.name)
    } else {
        source.name.clone()
    };
    let name_field = if names_it { "name" } else { "place" };
    if let Some(message) = name_error(item_type, &name, names_it) {
        check.error(name_field, message);
    }
    if operation == Operation::Rename && name == source.name {
        check.error("name", "That is its name already");
    }
    if operation == Operation::Convert && !source.text().is_some_and(parses_as_skill) {
        check.error("name", UNPARSED);
    }
    let same_place =
        source.place.as_ref().map(Place::reference) == place.as_ref().map(Place::reference);
    if operation == Operation::Move && same_place {
        check.error("place", "It is there already");
    }
    let target = place.as_ref().and_then(|place| {
        let keep_folder = operation != Operation::Convert && source.place.is_some();
        target_of(place, source, item_type, &name, keep_folder)
    });
    if let (Some(place), Some(target)) = (&place, &target)
        && check.errors.is_empty()
    {
        let inside = std::iter::once(&target.file)
            .chain(&target.folder)
            .all(|path| place.holds(item_type, path));
        if inside {
            check.target = Some(context.display(&target.file));
            check.target_free(context, name_field, target.top());
        } else {
            check.error(name_field, outside(place));
        }
    }
    if check.errors.is_empty() {
        let except = operation
            .removes_source()
            .then_some(source.item.id.as_str());
        let imports = target
            .as_ref()
            .filter(|target| imports_break(source, &target.file))
            .map(|_| IMPORTS_BREAK.to_string());
        let same_name = same_name_elsewhere(context, item_type, &name, except);
        let warnings: Vec<String> = imports.into_iter().chain(same_name).collect();
        check.warning = (!warnings.is_empty()).then(|| warnings.join(". "));
    }
    Evaluation {
        place,
        item_type,
        name,
        target,
        check,
    }
}

/// The place it goes to: the chosen one for Duplicate and Move, else its own.
fn chosen_place(
    context: &OpsContext,
    request: &TransferRequest,
    source: &SourceItem,
    item_type: ItemType,
    check: &mut OperationCheck,
) -> Option<Place> {
    if !request.operation.chooses_place() {
        return source.place.clone();
    }
    let Some(place) = &request.place else {
        check.error("place", "Choose where it goes");
        return None;
    };
    match context.places.resolve(context.detail.paths, place) {
        Ok(place) if place.takes(item_type) => Some(place),
        Ok(place) => {
            check.errors.push(not_taken(item_type, &place));
            None
        }
        Err(e) => {
            check.error("place", e.to_string());
            None
        }
    }
}

/// What is wrong with `name`: a new one follows New Item's rules; a kept one (the item's own folder or file name)
/// must still be a plain file name.
fn name_error(item_type: ItemType, name: &str, new: bool) -> Option<String> {
    match item_type {
        ItemType::ClaudeMd => None,
        _ if new => item_name_error(item_type, name),
        ItemType::Skill => file_name_error(name),
        _ => file_name_error(&format!("{name}{MARKDOWN}")),
    }
}

/// Whether a relative import of the CLAUDE.md file or rule that resolves now wouldn't from `target`.
fn imports_break(source: &SourceItem, target: &Path) -> bool {
    if !matches!(source.item_type(), ItemType::ClaudeMd | ItemType::Rule) {
        return false;
    }
    let (Some(text), Some(from), Some(to)) = (source.text(), source.file.parent(), target.parent())
    else {
        return false;
    };
    from != to
        && find_imports(text)
            .iter()
            .filter(|reference| !reference.starts_with('/') && !reference.starts_with('~'))
            .any(|reference| from.join(reference).is_file() && !to.join(reference).is_file())
}
