//! New Item: a skill, agent, rule, output style or CLAUDE.md file made from a template per type, at a place the
//! owner picks. The frontmatter is written by the editor's own composer, so a new file reads back as drafted.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::names::{bare, file_of, item_name_error};
use super::places::{NEW_ITEM_TYPES, Place, PlaceInfo, PlaceKind, PlaceRef, not_taken, outside};
use super::source::{item_of_row, refuse_real};
use super::{OperationCheck, OpsContext, same_name_elsewhere};
use crate::edits::draft::{self, Draft, DraftField, DraftValue};
use crate::edits::plan::{Landing, Plan, PlannedFile};
use crate::edits::target::EditKind;
use crate::error::{AppError, AppResult};
use crate::scan::names::humanize;
use crate::scan::schema::schema;
use crate::scan::{ItemType, Source, type_info, type_named};

/// What the sheet is preselected from: the selected row and the sidebar group.
#[derive(Deserialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", default)]
pub struct NewItemHint {
    pub row: Option<String>,
    pub group: Option<String>,
}

/// What the page asks to make.
#[derive(Deserialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewItemRequest {
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub place: PlaceRef,
    /// A skill's or agent's name, a rule's or output style's file name; unused for a CLAUDE.md file.
    pub name: String,
    pub description: String,
    /// A rule's globs ("Applies to").
    pub paths: Vec<String>,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct TypeChoice {
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub label: String,
}

/// What the New Item sheet starts from.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct NewItemForm {
    pub types: Vec<TypeChoice>,
    pub places: Vec<PlaceInfo>,
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub place: PlaceRef,
    pub check: OperationCheck,
}

/// The sheet, with the type and place of the selected row or sidebar group.
pub fn form(context: &OpsContext, hint: &NewItemHint) -> AppResult<NewItemForm> {
    refuse_real(context.detail.paths)?;
    let paths = context.detail.paths;
    let row_item = hint
        .row
        .as_deref()
        .and_then(|row| item_of_row(context.detail, row));
    let item_type = row_item
        .map(|item| item.item_type)
        .filter(|item_type| NEW_ITEM_TYPES.contains(item_type))
        .or_else(|| {
            let group = hint.group.as_deref()?;
            type_named(group)
                .map(|info| info.item_type)
                .filter(|item_type| NEW_ITEM_TYPES.contains(item_type))
        })
        .unwrap_or(ItemType::Skill);
    let from_group = || {
        let source = source_of_key(hint.group.as_deref()?)?;
        context.places.of_source(paths, &source)
    };
    let open_user = || {
        context.places.resolve(
            paths,
            &PlaceRef {
                kind: PlaceKind::User,
                root: context.places.selection().profile.clone(),
            },
        )
    };
    let place = row_item
        .and_then(|item| context.places.of_source(paths, &item.source))
        .or_else(from_group)
        .map(|place| fitting(context, place, item_type))
        .map_or_else(open_user, Ok)?;
    let request = NewItemRequest {
        item_type,
        place: place.reference(),
        name: String::new(),
        description: String::new(),
        paths: Vec::new(),
    };
    Ok(NewItemForm {
        types: NEW_ITEM_TYPES
            .iter()
            .map(|&item_type| TypeChoice {
                item_type,
                label: type_info(item_type).label.to_string(),
            })
            .collect(),
        places: context.places.infos(paths),
        item_type,
        place: place.reference(),
        check: check(context, &request)?,
    })
}

/// The source a sidebar group of Sources or Files mode stands for, among those New Item writes to.
fn source_of_key(key: &str) -> Option<Source> {
    [Source::User, Source::Project, Source::ProjectLocal]
        .into_iter()
        .find(|source| source.key() == key)
}

/// `place`, or its project's shared files when only a CLAUDE.md goes there and the type is another.
fn fitting(context: &OpsContext, place: Place, item_type: ItemType) -> Place {
    if place.takes(item_type) {
        return place;
    }
    context
        .places
        .resolve(
            context.detail.paths,
            &PlaceRef {
                kind: PlaceKind::Project,
                root: place.root.clone(),
            },
        )
        .unwrap_or(place)
}

/// The file `request` would make and what blocks it; nothing is written.
pub fn check(context: &OpsContext, request: &NewItemRequest) -> AppResult<OperationCheck> {
    Ok(evaluate(context, request)?.0)
}

/// The plan that makes the item, and where it shows.
pub fn plan(context: &OpsContext, request: &NewItemRequest) -> AppResult<(Plan, Landing)> {
    let (check, target) = evaluate(context, request)?;
    check.refuse()?;
    let Some((place, path)) = target else {
        return Err(AppError::Invalid("Choose where it goes".into()));
    };
    let content = content(request)?;
    let display = context.display(&path);
    let label = type_info(request.item_type).label;
    let summary = match request.item_type {
        ItemType::ClaudeMd => format!("New CLAUDE.md file in {}", place.label),
        _ => format!(
            "New {} {}",
            label.to_lowercase(),
            bare(request.item_type, &request.name)
        ),
    };
    let landing = context.landing(&path, &place, &summary);
    Ok((
        Plan {
            summary,
            files: vec![PlannedFile::create(
                &path,
                display,
                "",
                &content,
                "New file".into(),
            )],
            cost: None,
        },
        landing,
    ))
}

fn evaluate(
    context: &OpsContext,
    request: &NewItemRequest,
) -> AppResult<(OperationCheck, Option<(Place, PathBuf)>)> {
    refuse_real(context.detail.paths)?;
    let item_type = request.item_type;
    if !NEW_ITEM_TYPES.contains(&item_type) {
        return Err(AppError::Invalid(format!(
            "New Item doesn't make {}",
            type_info(item_type).plural.to_lowercase()
        )));
    }
    let mut check = OperationCheck::default();
    let name = bare(item_type, &request.name);
    let named = item_type != ItemType::ClaudeMd;
    if named && let Some(message) = item_name_error(item_type, &name) {
        check.error("name", message);
    }
    for error in field_errors(request, &name)? {
        check.errors.push(error);
    }
    let place = match context.places.resolve(context.detail.paths, &request.place) {
        Ok(place) if place.takes(item_type) => Some(place),
        Ok(place) => {
            check.errors.push(not_taken(item_type, &place));
            None
        }
        Err(e) => {
            check.error("place", e.to_string());
            None
        }
    };
    let path = place.as_ref().and_then(|place| match item_type {
        ItemType::ClaudeMd => place.claude_md(),
        _ if name.is_empty() => None,
        _ => place
            .type_dir(item_type)
            .map(|dir| dir.join(file_of(item_type, &name))),
    });
    if let (Some(place), Some(path)) = (&place, &path) {
        check.target = Some(context.display(path));
        // A skill's folder must be free, not only its SKILL.md.
        let top = match item_type {
            ItemType::Skill => path.parent().unwrap_or(path),
            _ => path,
        };
        let field = if named { "name" } else { "place" };
        if !check.errors.iter().any(|error| error.field == field) {
            if place.holds(item_type, path) {
                check.target_free(context, field, top);
            } else {
                check.error(field, outside(place));
            }
        }
    }
    if check.errors.is_empty() && named {
        check.warning = same_name_elsewhere(context, item_type, &name, None);
    }
    Ok((check, place.zip(path)))
}

/// The schema's own rules for the fields the sheet fills (lengths, one line, list entries), and the required
/// ones left empty.
fn field_errors(request: &NewItemRequest, name: &str) -> AppResult<Vec<draft::FieldError>> {
    if request.item_type == ItemType::ClaudeMd {
        return Ok(Vec::new());
    }
    let kind = EditKind::Markdown(request.item_type);
    let draft = draft_for(request, name);
    let mut errors: Vec<draft::FieldError> = draft::errors(kind, "", &draft)?
        .into_iter()
        .filter(|error| error.field != "name" && error.field != "body")
        .collect();
    for spec in schema().fields(request.item_type) {
        if spec.key == "description" && spec.required && request.description.trim().is_empty() {
            errors.push(draft::FieldError::new(
                "description",
                format!("{} is required", spec.label),
            ));
        }
    }
    Ok(errors)
}

/// The frontmatter fields the sheet sets and the template's body.
fn draft_for(request: &NewItemRequest, name: &str) -> Draft {
    let item_type = request.item_type;
    let fields = schema()
        .fields(item_type)
        .iter()
        .map(|spec| DraftField {
            key: spec.key.clone(),
            value: match spec.key.as_str() {
                "name" => DraftValue::Text { text: name.into() },
                "description" => DraftValue::Text {
                    text: request.description.trim().into(),
                },
                "paths" if item_type == ItemType::Rule => DraftValue::List {
                    items: request.paths.clone(),
                },
                _ => DraftValue::of(spec, None),
            },
        })
        .collect();
    Draft::Markdown {
        fields,
        body: template(item_type, name),
    }
}

/// What a new item of `item_type` says before the owner writes its body.
fn template(item_type: ItemType, name: &str) -> String {
    let title = humanize(name);
    match item_type {
        ItemType::Skill => {
            format!("# {title}\n\nWhat Claude does when it uses this skill, step by step.")
        }
        ItemType::Agent => {
            "Describe the agent's role, what it looks at and what it reports back.".into()
        }
        ItemType::Rule => format!("# {title}\n\n- What Claude should do."),
        ItemType::OutputStyle => format!("# {title}\n\nHow Claude should write its answers."),
        _ => "# Instructions\n\n- What Claude should know in every session.".into(),
    }
}

/// The new file's text.
fn content(request: &NewItemRequest) -> AppResult<String> {
    let name = bare(request.item_type, &request.name);
    match request.item_type {
        ItemType::ClaudeMd => Ok(format!("{}\n", template(ItemType::ClaudeMd, &name))),
        item_type => draft::compose(
            EditKind::Markdown(item_type),
            "",
            &draft_for(request, &name),
        ),
    }
}
