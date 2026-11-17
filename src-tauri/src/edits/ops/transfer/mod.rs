//! Duplicate, Move, Rename and Convert to Skill: the item's files (a skill's whole folder) land at a new place or
//! under a new name; a skill's or agent's frontmatter `name` follows a new name; a move removes the sources only
//! after every copy is in place and prunes the folders it emptied. Nothing is ever overwritten. `evaluate` says
//! where it lands and what blocks it, `files` plans the files, `rewrite` the item's new text.

mod evaluate;
mod files;
mod rewrite;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::names::{copy_name, skill_name_of_command};
use super::places::{Place, PlaceInfo, PlaceRef};
use super::source::{SourceItem, refuse_real, source_item};
use super::{OperationCheck, OpsContext};
use crate::edits::plan::{Landing, Plan};
use crate::edits::target;
use crate::error::{AppError, AppResult};
use crate::scan::ItemType;
use evaluate::{evaluate, target_of};
use files::planned_files;

#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Duplicate,
    Move,
    Rename,
    /// A legacy command becomes a skill folder with a SKILL.md.
    Convert,
}

impl Operation {
    /// The sources go away once the new files are in place.
    fn removes_source(self) -> bool {
        self != Operation::Duplicate
    }

    /// The owner chooses where it goes.
    fn chooses_place(self) -> bool {
        matches!(self, Operation::Duplicate | Operation::Move)
    }

    fn verb(self) -> &'static str {
        match self {
            Operation::Duplicate => "Duplicate",
            Operation::Move => "Move",
            Operation::Rename => "Rename",
            Operation::Convert => "Convert",
        }
    }
}

/// The operations a row's menus offer for an item of `item_type` (none for a file no item stands for): Duplicate,
/// Move and Rename, and Convert to Skill for a legacy command. Running one says why it can't be done.
pub fn offered(item_type: Option<ItemType>) -> Vec<Operation> {
    if item_type.is_none() {
        return Vec::new();
    }
    let mut operations = vec![Operation::Duplicate, Operation::Move, Operation::Rename];
    if item_type == Some(ItemType::Command) {
        operations.push(Operation::Convert);
    }
    operations
}

/// What the page asks for: the operation on the row `id`, to `place` (Duplicate, Move) as `name`.
#[derive(Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    pub operation: Operation,
    pub id: String,
    pub place: Option<PlaceRef>,
    pub name: String,
}

/// What the operation's sheet starts from.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct TransferForm {
    pub operation: Operation,
    pub id: String,
    /// `Duplicate Release notes`.
    pub title: String,
    /// The button that reviews it: `Duplicate`, `Move`, `Rename`, `Convert`.
    pub action: String,
    pub name: String,
    /// The name field shows (not for Move, which keeps the name, nor for a CLAUDE.md file).
    pub name_editable: bool,
    /// Where it may go; empty when the place is fixed (Rename, Convert).
    pub places: Vec<PlaceInfo>,
    pub place: Option<PlaceRef>,
    pub check: OperationCheck,
}

/// The sheet for `operation` on the row `id`; `read_only` or `invalid` with the reason when it can't be done.
pub fn form(context: &OpsContext, operation: Operation, id: &str) -> AppResult<TransferForm> {
    let source = start(context, operation, id)?;
    let item_type = source.item_type();
    let places: Vec<PlaceInfo> = if operation.chooses_place() {
        context
            .places
            .infos(context.detail.paths)
            .into_iter()
            .filter(|info| {
                context
                    .places
                    .resolve(context.detail.paths, &info.place)
                    .is_ok_and(|place| place.takes(item_type))
            })
            .collect()
    } else {
        Vec::new()
    };
    let own = source.place.as_ref().map(Place::reference);
    let place = match operation {
        Operation::Duplicate => own.clone().or_else(|| first_user(&places)),
        Operation::Move => places
            .iter()
            .map(|info| info.place.clone())
            .find(|place| Some(place) != own.as_ref()),
        Operation::Rename | Operation::Convert => own.clone(),
    };
    let name = default_name(context, operation, &source, place.as_ref())?;
    let request = TransferRequest {
        operation,
        id: id.into(),
        place: place.clone(),
        name: name.clone(),
    };
    let check = evaluate(context, &request, &source).check;
    Ok(TransferForm {
        operation,
        id: id.into(),
        title: format!("{} {}", operation.verb(), source.item.name),
        action: operation.verb().into(),
        name_editable: operation != Operation::Move && item_type != ItemType::ClaudeMd,
        name,
        places,
        place,
        check,
    })
}

/// The open profile's user folder, else the first place.
fn first_user(places: &[PlaceInfo]) -> Option<PlaceRef> {
    places
        .iter()
        .find(|info| info.current && info.place.kind == super::places::PlaceKind::User)
        .or(places.first())
        .map(|info| info.place.clone())
}

/// The target and what blocks it for `request`; nothing is written.
pub fn check(context: &OpsContext, request: &TransferRequest) -> AppResult<OperationCheck> {
    let source = start(context, request.operation, &request.id)?;
    Ok(evaluate(context, request, &source).check)
}

/// The plan for `request` and where its result shows.
pub fn plan(context: &OpsContext, request: &TransferRequest) -> AppResult<(Plan, Landing)> {
    let source = start(context, request.operation, &request.id)?;
    let evaluation = evaluate(context, request, &source);
    evaluation.check.refuse()?;
    let (Some(place), Some(target)) = (evaluation.place, evaluation.target) else {
        return Err(AppError::Invalid("Choose where it goes".into()));
    };
    let files = planned_files(
        context,
        request.operation,
        &source,
        &place,
        evaluation.item_type,
        &evaluation.name,
        &target,
    )?;
    let summary = match request.operation {
        Operation::Duplicate
            if source.place.as_ref().map(Place::reference) == Some(place.reference()) =>
        {
            format!("Duplicate {} as {}", source.item.name, evaluation.name)
        }
        Operation::Duplicate | Operation::Move => {
            format!(
                "{} {} to {}",
                request.operation.verb(),
                source.item.name,
                place.label
            )
        }
        Operation::Rename => format!("Rename {} to {}", source.item.name, evaluation.name),
        Operation::Convert => format!("Convert {} to a skill", source.item.name),
    };
    let landing = context.landing(&target.file, &place, &summary);
    Ok((
        Plan {
            summary,
            files,
            cost: None,
        },
        landing,
    ))
}

/// The item of the row, when `operation` may start from it: a move needs a source the owner may change.
fn start<'a>(
    context: &OpsContext<'a>,
    operation: Operation,
    id: &str,
) -> AppResult<SourceItem<'a>> {
    refuse_real(context.detail.paths)?;
    if operation.removes_source() {
        // The editor's reasons: managed, synced, plugin items and read-only locations.
        target::resolve(context.detail, id)?;
    }
    let source = source_item(
        context.detail,
        context.places,
        id,
        !operation.removes_source(),
    )?;
    match operation {
        Operation::Convert if source.item_type() != ItemType::Command => {
            return Err(AppError::Invalid(
                "Only a command converts to a skill".into(),
            ));
        }
        Operation::Rename if source.item_type() == ItemType::ClaudeMd => {
            return Err(AppError::Invalid("A CLAUDE.md file keeps its name".into()));
        }
        _ => {}
    }
    if operation.removes_source() {
        if source.place.is_none() {
            return Err(AppError::ReadOnly(format!(
                "{} items stay where they are",
                source.item.source.label()
            )));
        }
        for path in source
            .files
            .iter()
            .map(|(path, _)| path)
            .chain(&source.folder)
        {
            context.writer.check(path)?;
        }
    }
    Ok(source)
}

/// The name the sheet starts on: a command's with its folders as a skill's (`git/status` → `git-status`), the
/// first free copy name in the item's own place, else its own.
fn default_name(
    context: &OpsContext,
    operation: Operation,
    source: &SourceItem,
    place: Option<&PlaceRef>,
) -> AppResult<String> {
    match operation {
        Operation::Convert => Ok(skill_name_of_command(
            &source.subfolder.join(&source.name).to_string_lossy(),
        )),
        Operation::Duplicate
            if source.item_type() != ItemType::ClaudeMd
                && source.place.as_ref().map(Place::reference).as_ref() == place =>
        {
            let Some(place) =
                place.and_then(|place| context.places.resolve(context.detail.paths, place).ok())
            else {
                return Ok(source.name.clone());
            };
            copy_name(&source.name, |name| {
                target_of(&place, source, source.item_type(), name, true)
                    .is_some_and(|target| std::fs::symlink_metadata(target.top()).is_ok())
            })
        }
        _ => Ok(source.name.clone()),
    }
}
