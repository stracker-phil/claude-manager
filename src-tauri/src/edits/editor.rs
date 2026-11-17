//! The item editor's core, for the Tauri commands: the form a row starts from, the live check of a draft
//! (errors and cost change), and the plan that saves it. Pure but for reading the row's file.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

use super::draft::lint::{self, Subject};
use super::draft::{self, Draft, FieldError};
use super::plan::{CostChange, Plan, PlannedFile, cost_change};
use super::target::{self, EditKind, Target, file_name};
use super::writer::{FileWriter, Fingerprint};
use crate::cost::CostContext;
use crate::detail::DetailContext;
use crate::detail::facts::Issue;
use crate::detail::properties::{Property, generic};
use crate::environment::profiles::tildify;
use crate::error::{AppError, AppResult};
use crate::scan::names::humanize;
use crate::scan::schema::FieldSpec;
use crate::scan::{ItemType, frontmatter, type_info};

/// What the editor starts from for a row.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct EditForm {
    /// The row id it was asked for.
    pub id: String,
    pub draft: Draft,
    /// The schema's fields of `draft.fields`, in order; empty for a file edited as text.
    pub specs: Vec<FieldSpec>,
    /// Frontmatter fields the schema doesn't know, shown as they are; saving keeps them.
    pub kept: Vec<Property>,
    /// The field the title edits in place (`name`); `None` when the title is the file's name.
    pub title_field: Option<String>,
    pub title: String,
    /// The type's label (`Skill`), or `File`.
    pub kind_label: String,
    pub display_path: String,
    /// How the source editor shows the body or text.
    pub language: SourceLanguage,
    /// The file's fingerprint when the draft was made; planning refuses a file that changed since.
    pub base: String,
    pub check: DraftCheck,
}

/// The source editor's syntax colors: Markdown for Markdown items (also one edited as text because its
/// frontmatter doesn't parse) and `.md` files, none for other text.
#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum SourceLanguage {
    Markdown,
    Plain,
}

fn source_language(target: &Target) -> SourceLanguage {
    let markdown_file = target.path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
    });
    if markdown_file || matches!(target.kind, EditKind::Markdown(_)) {
        SourceLanguage::Markdown
    } else {
        SourceLanguage::Plain
    }
}

/// A draft's errors, its warnings and hints, and what it does to the item's cost.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct DraftCheck {
    /// What blocks saving.
    pub errors: Vec<FieldError>,
    /// Warnings and hints (`draft::lint`), worst first; they don't block saving. Missing when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Issue>>", optional)]
    pub issues: Vec<Issue>,
    /// The same issues by the field of the form they show under (a schema field, a kept field, `body` or `text`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, Vec<Issue>>>", optional)]
    pub by_field: BTreeMap<String, Vec<Issue>>,
    /// The issues about no field of the form, shown at the head.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Issue>>", optional)]
    pub unplaced: Vec<Issue>,
    /// `None` for a file that is no item.
    pub cost: Option<CostChange>,
}

/// Where the editor reads from: the open environment, the cost context and the writer's policy.
pub struct EditContext<'a> {
    pub detail: &'a DetailContext<'a>,
    pub cost: &'a CostContext,
    pub writer: &'a FileWriter,
}

/// The row's file when the owner may edit it.
fn writable<'a>(context: &EditContext<'a>, id: &str) -> AppResult<Target<'a>> {
    let target = target::resolve(context.detail, id)?;
    context.writer.check(&target.path)?;
    Ok(target)
}

/// Why the row `id` can't be edited; `None` when it can.
pub fn blocked(context: &EditContext, id: &str) -> Option<String> {
    writable(context, id).err().map(|e| e.to_string())
}

/// The row's writable file, its text and how it is edited.
fn load<'a>(context: &EditContext<'a>, id: &str) -> AppResult<(Target<'a>, String, EditKind)> {
    let target = writable(context, id)?;
    let text = draft::read(&target.path)?;
    let kind = draft::effective_kind(target.kind, &text);
    Ok((target, text, kind))
}

fn fingerprint(text: &str) -> String {
    Fingerprint::of(text.as_bytes()).to_string()
}

/// The form to edit the row `id`.
pub fn form(context: &EditContext, id: &str) -> AppResult<EditForm> {
    let (target, text, kind) = load(context, id)?;
    let draft = draft::draft_of(kind, &text);
    let specs = draft::specs(kind).to_vec();
    let titled_by_name = matches!(
        kind,
        EditKind::Markdown(ItemType::Skill | ItemType::Agent | ItemType::OutputStyle)
    ) && specs.iter().any(|spec| spec.key == "name");
    let title_field = titled_by_name.then(|| "name".to_string());
    let (title, kind_label) = match target.item {
        Some((item, _)) => (
            item.name.clone(),
            type_info(item.item_type).label.to_string(),
        ),
        None => (file_name(&target.path), "File".into()),
    };
    let check = draft_check(context, &target, kind, &text, &draft)?;
    Ok(EditForm {
        id: id.into(),
        kept: draft::unknown_fields(kind, &text)
            .iter()
            .map(|field| Property::new(&field.key, &humanize(&field.key), generic(&field.value)))
            .collect(),
        draft,
        specs,
        title_field,
        title,
        kind_label,
        display_path: tildify(context.detail.paths.home(), &target.path),
        language: source_language(&target),
        base: fingerprint(&text),
        check,
    })
}

/// The errors of `draft` and its cost change, as the editor shows them while typing.
pub fn check(context: &EditContext, id: &str, draft: &Draft) -> AppResult<DraftCheck> {
    let (target, text, kind) = load(context, id)?;
    draft_check(context, &target, kind, &text, draft)
}

fn draft_check(
    context: &EditContext,
    target: &Target,
    kind: EditKind,
    text: &str,
    draft: &Draft,
) -> AppResult<DraftCheck> {
    let errors = draft::errors(kind, text, draft)?;
    let after = draft::compose(kind, text, draft).ok();
    let cost = target
        .item
        .zip(after.as_deref())
        .map(|((item, listed), after)| cost_change(item, listed, after, context.cost));
    let issues = after
        .map(|after| draft_issues(context, target, kind, &after, draft))
        .unwrap_or_default();
    let (by_field, unplaced) = place(kind, text, &issues);
    Ok(DraftCheck {
        errors,
        issues,
        by_field,
        unplaced,
        cost,
    })
}

/// `issues` grouped by the form's field each is about; the ones about a field the form doesn't show (or none)
/// are unplaced.
fn place(
    kind: EditKind,
    text: &str,
    issues: &[Issue],
) -> (BTreeMap<String, Vec<Issue>>, Vec<Issue>) {
    let whole = match kind {
        EditKind::Markdown(_) => draft::BODY_FIELD,
        EditKind::Text { .. } => draft::TEXT_FIELD,
    };
    let kept = draft::unknown_fields(kind, text);
    let shown = |field: &str| {
        field == whole
            || draft::specs(kind).iter().any(|spec| spec.key == field)
            || kept.iter().any(|known| known.key == field)
    };
    let mut by_field: BTreeMap<String, Vec<Issue>> = BTreeMap::new();
    let mut unplaced = Vec::new();
    for issue in issues {
        match issue.field.as_deref().filter(|field| shown(field)) {
            Some(field) => by_field
                .entry(field.to_string())
                .or_default()
                .push(issue.clone()),
            None => unplaced.push(issue.clone()),
        }
    }
    (by_field, unplaced)
}

/// The validation pass on the draft: the fields as the saved file would read them (unknown ones included), the
/// body as the editor holds it, so the ranges match the editor's text.
fn draft_issues(
    context: &EditContext,
    target: &Target,
    kind: EditKind,
    after: &str,
    draft: &Draft,
) -> Vec<Issue> {
    let (EditKind::Markdown(item_type), Draft::Markdown { body, .. }) = (kind, draft) else {
        return Vec::new();
    };
    let fields = frontmatter::parse(after, item_type).fields;
    let (id, slug) = target
        .item
        .map_or(("", ""), |(item, _)| (item.id.as_str(), item.slug.as_str()));
    let subject = Subject {
        item_type,
        id,
        slug,
        path: Some(&target.path),
        fields: &fields,
        body,
        imports_reported: false,
    };
    lint::issues(
        &subject,
        &context.detail.environment.items,
        context.detail.paths.home(),
    )
}

/// The plan that saves `draft` to the row's file, made from the file as it was when the editor opened (`base`).
pub fn plan(context: &EditContext, id: &str, draft: &Draft, base: &str) -> AppResult<Plan> {
    let (target, text, kind) = load(context, id)?;
    if fingerprint(&text) != base {
        return Err(AppError::Conflict(format!(
            "{} changed on disk since you started editing; cancel and edit it again",
            file_name(&target.path)
        )));
    }
    if let Some(error) = draft::errors(kind, &text, draft)?.into_iter().next() {
        return Err(AppError::InvalidField {
            field: error.field,
            message: error.message,
        });
    }
    let after = draft::compose(kind, &text, draft)?;
    let display_path = tildify(context.detail.paths.home(), &target.path);
    let (summary, cost) = match target.item {
        Some((item, listed)) => (
            format!("Save {}", item.name),
            Some(cost_change(item, listed, &after, context.cost)),
        ),
        None => (format!("Save {}", file_name(&target.path)), None),
    };
    Ok(Plan {
        summary,
        files: vec![PlannedFile::write(
            &target.path,
            display_path,
            &text,
            &after,
        )],
        cost,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;
    use crate::cost::{ContentKind, Cost, estimate};
    use crate::detail::facts::{Severity, TextRange};
    use crate::edits::draft::{DraftField, DraftValue};
    use crate::edits::writer::{FileChange, WritePolicy};
    use crate::environment::selection::Selection;
    use crate::environment::session::EnvironmentState;
    use crate::environment::{cost_context, resolve};
    use crate::error::ErrorKind;
    use crate::list::file_id;
    use crate::scan::Source;
    use crate::test_support::demo::{DemoWorld, PLUGIN_ID, seed};
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    const CORE: u32 = 16_000;

    const AGENT_DESCRIPTION: &str =
        "Reviews a diff for correctness, naming and missing tests. Use after finishing a change.";

    struct World {
        _dir: tempfile::TempDir,
        world: DemoWorld,
        state: EnvironmentState,
    }

    fn world() -> World {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let state = listed_environment(
            world.paths(),
            Selection {
                profile: world.default_profile().dir().to_path_buf(),
                project: None,
            },
        );
        World {
            _dir: dir,
            world,
            state,
        }
    }

    impl World {
        fn writer(&self) -> FileWriter {
            FileWriter::new(WritePolicy::for_paths(
                self.world.paths(),
                &[self.world.default_profile()],
            ))
        }

        fn with<R>(&self, writer: &FileWriter, run: impl FnOnce(&EditContext) -> R) -> R {
            self.state
                .with_context(self.world.paths(), CORE, |scan, context, selection| {
                    let environment = resolve(scan, context);
                    let detail = DetailContext {
                        paths: self.world.paths(),
                        selection,
                        environment: &environment,
                        scan,
                    };
                    run(&EditContext {
                        detail: &detail,
                        cost: &cost_context(context),
                        writer,
                    })
                })
        }

        fn id_of(&self, source: Source, item_type: ItemType, slug: &str) -> String {
            self.with(&self.writer(), |context| {
                context
                    .detail
                    .environment
                    .items
                    .iter()
                    .find(|item| {
                        item.source == source && item.item_type == item_type && item.slug == slug
                    })
                    .map(|item| item.id.clone())
                    .unwrap_or_else(|| panic!("no {item_type:?} `{slug}`"))
            })
        }

        fn first_id_of(&self, source: Source, item_type: ItemType) -> String {
            self.with(&self.writer(), |context| {
                context
                    .detail
                    .environment
                    .items
                    .iter()
                    .find(|item| item.source == source && item.item_type == item_type)
                    .map(|item| item.id.clone())
                    .unwrap_or_else(|| panic!("no {item_type:?}"))
            })
        }

        fn agent_id(&self) -> String {
            self.id_of(Source::User, ItemType::Agent, "code-reviewer")
        }

        fn path_of(&self, id: &str) -> PathBuf {
            self.with(&self.writer(), |context| {
                context
                    .detail
                    .scan
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.path.clone())
                    .unwrap_or_else(|| panic!("no file for {id}"))
            })
        }

        fn listed_cost(&self, id: &str) -> Cost {
            self.with(&self.writer(), |context| {
                context
                    .detail
                    .environment
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| item.cost)
                    .unwrap_or_else(|| panic!("no item {id}"))
            })
        }

        fn form(&self, id: &str) -> AppResult<EditForm> {
            self.with(&self.writer(), |context| form(context, id))
        }

        fn check(&self, id: &str, draft: &Draft) -> AppResult<DraftCheck> {
            self.with(&self.writer(), |context| check(context, id, draft))
        }

        fn plan(&self, id: &str, draft: &Draft, base: &str) -> AppResult<Plan> {
            self.with(&self.writer(), |context| plan(context, id, draft, base))
        }

        fn blocked(&self, id: &str) -> Option<String> {
            self.with(&self.writer(), |context| blocked(context, id))
        }
    }

    fn text(value: &str) -> DraftValue {
        DraftValue::Text { text: value.into() }
    }

    fn list(items: &[&str]) -> DraftValue {
        DraftValue::List {
            items: items.iter().map(|item| item.to_string()).collect(),
        }
    }

    fn with_field(draft: &Draft, key: &str, value: DraftValue) -> Draft {
        let Draft::Markdown { fields, body } = draft else {
            panic!("not a draft of fields")
        };
        Draft::Markdown {
            fields: fields
                .iter()
                .map(|field| DraftField {
                    key: field.key.clone(),
                    value: if field.key == key {
                        value.clone()
                    } else {
                        field.value.clone()
                    },
                })
                .collect(),
            body: body.clone(),
        }
    }

    fn with_body(draft: &Draft, body: &str) -> Draft {
        let Draft::Markdown { fields, .. } = draft else {
            panic!("not a draft of fields")
        };
        Draft::Markdown {
            fields: fields.clone(),
            body: body.into(),
        }
    }

    fn shown_body(draft: &Draft) -> String {
        let Draft::Markdown { body, .. } = draft else {
            panic!("not a draft of fields")
        };
        body.clone()
    }

    fn kind_of<T: std::fmt::Debug>(result: AppResult<T>) -> ErrorKind {
        result.unwrap_err().kind()
    }

    fn message_of<T: std::fmt::Debug>(result: AppResult<T>) -> String {
        result.unwrap_err().to_string()
    }

    fn read(path: &std::path::Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn the_form_of_an_agent_holds_its_fields_in_schema_order_and_the_files_fingerprint() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);

        let form = world.form(&id).unwrap();

        assert_eq!(form.id, id);
        assert_eq!(form.title, "Code reviewer");
        assert_eq!(form.kind_label, "Agent");
        assert_eq!(form.title_field.as_deref(), Some("name"));
        assert_eq!(form.display_path, "~/.claude/agents/code-reviewer.md");
        assert_eq!(
            form.base,
            Fingerprint::of(read(&path).as_bytes()).to_string()
        );
        assert_eq!(form.kept, Vec::<Property>::new());
        let keys: Vec<&str> = form.specs.iter().map(|spec| spec.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "name",
                "description",
                "tools",
                "disallowedTools",
                "model",
                "permissionMode",
                "skills",
                "color"
            ]
        );
        assert_eq!(
            form.draft,
            Draft::Markdown {
                fields: vec![
                    DraftField { key: "name".into(), value: text("code-reviewer") },
                    DraftField { key: "description".into(), value: text(AGENT_DESCRIPTION) },
                    DraftField { key: "tools".into(), value: list(&["Read", "Grep", "Glob"]) },
                    DraftField { key: "disallowedTools".into(), value: list(&[]) },
                    DraftField { key: "model".into(), value: text("sonnet") },
                    DraftField { key: "permissionMode".into(), value: text("") },
                    DraftField { key: "skills".into(), value: list(&[]) },
                    DraftField { key: "color".into(), value: text("") },
                ],
                body: "You review code changes. Report real problems first (bugs, missing error handling, untested behavior),\nthen naming and structure. Quote the lines you mean. Never rewrite the code yourself.".into(),
            }
        );
    }

    #[test]
    fn a_form_starts_without_errors_and_with_an_unchanged_cost() {
        let world = world();
        let id = world.agent_id();

        let check = world.form(&id).unwrap().check;

        let cost = check.cost.unwrap();
        assert_eq!(check.errors, Vec::<FieldError>::new());
        assert_eq!(cost.before, world.listed_cost(&id));
        assert_eq!(cost.after, cost.before);
        assert!(cost.counted);
        assert_eq!(cost.text, "The cost stays the same");
    }

    #[test]
    fn the_check_names_the_fields_with_errors_while_typing() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;

        for (field, value, expected) in [
            (
                "description",
                text(""),
                FieldError::new("description", "Description is required"),
            ),
            (
                "name",
                text("Code Reviewer"),
                FieldError::new("name", "Lowercase letters, digits and hyphens only"),
            ),
            (
                "model",
                text("a\nb"),
                FieldError::new("model", "One line only"),
            ),
        ] {
            let check = world.check(&id, &with_field(&draft, field, value)).unwrap();

            assert_eq!(check.errors, [expected], "{field}");
        }
    }

    #[test]
    fn the_check_states_the_cost_change_of_the_draft() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;
        let before = world.listed_cost(&id);
        let new_body = format!("{}\n\nAlso check the docs.", shown_body(&draft));
        let draft = with_body(
            &with_field(&draft, "description", text("Reviews a diff.")),
            &new_body,
        );
        let every_session = estimate("- code-reviewer: Reviews a diff.", ContentKind::Prose);
        let when_used = estimate(&format!("\n{new_body}\n"), ContentKind::Prose);

        let cost = world.check(&id, &draft).unwrap().cost.unwrap();

        assert_eq!(cost.before, before);
        assert_eq!(
            cost.after,
            Cost {
                every_session,
                when_used
            }
        );
        assert_eq!(
            cost.text,
            format!(
                "Every session ≈ {} → {every_session} (−{}) · When used ≈ {} → {when_used} (+{})",
                before.every_session,
                before.every_session - every_session,
                before.when_used,
                when_used - before.when_used
            )
        );
    }

    #[test]
    fn saving_an_agent_edit_changes_only_the_edited_lines_and_places_a_new_field_after_its_predecessor()
     {
        let probe = world();
        let original = read(&probe.path_of(&probe.agent_id()));
        let description_line = format!("description: {AGENT_DESCRIPTION}");

        for (field, value, expected) in [
            (
                "description",
                text("Reviews a diff for bugs."),
                original.replace(&description_line, "description: Reviews a diff for bugs."),
            ),
            (
                "disallowedTools",
                list(&["Bash", "Write"]),
                original.replace(
                    "tools: Read, Grep, Glob\n",
                    "tools: Read, Grep, Glob\ndisallowedTools: Bash, Write\n",
                ),
            ),
            (
                "tools",
                list(&["Read", "Grep"]),
                original.replace("tools: Read, Grep, Glob", "tools: Read, Grep"),
            ),
            (
                "model",
                text("opus"),
                original.replace("model: sonnet", "model: opus"),
            ),
            ("model", text(""), original.replace("model: sonnet\n", "")),
            (
                "color",
                text("blue"),
                original.replace("model: sonnet\n", "model: sonnet\ncolor: blue\n"),
            ),
        ] {
            let world = world();
            let id = world.agent_id();
            let path = world.path_of(&id);
            let form = world.form(&id).unwrap();

            let plan = world
                .plan(&id, &with_field(&form.draft, field, value), &form.base)
                .unwrap();
            plan.apply(&world.writer()).unwrap();

            assert_eq!(read(&path), expected, "{field}");
        }
    }

    #[test]
    fn the_plan_of_an_agent_edit_has_the_item_name_the_diff_and_the_cost_change() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let before = world.listed_cost(&id);
        let form = world.form(&id).unwrap();
        let draft = with_field(&form.draft, "description", text("Reviews a diff for bugs."));
        let draft = with_field(&draft, "disallowedTools", list(&["Bash", "Write"]));
        let draft = with_field(&draft, "model", text(""));
        let draft = with_field(&draft, "color", text("blue"));
        let new_body = "Report real problems first.";
        let draft = with_body(&draft, new_body);

        let plan = world.plan(&id, &draft, &form.base).unwrap();

        let original = read(&path);
        let expected = format!(
            "---\nname: code-reviewer\ndescription: Reviews a diff for bugs.\ntools: Read, Grep, Glob\ndisallowedTools: Bash, Write\ncolor: blue\n---\n\n{new_body}\n"
        );
        assert_eq!(plan.summary, "Save Code reviewer");
        assert_eq!(plan.files.len(), 1);
        let file = &plan.files[0];
        assert_eq!(file.diff.path, path);
        assert_eq!(file.diff.display_path, "~/.claude/agents/code-reviewer.md");
        assert_eq!(
            file.change,
            FileChange::Write {
                path: path.clone(),
                expected: Fingerprint::of(original.as_bytes()),
                content: expected.clone(),
            }
        );
        let cost = plan.cost.clone().unwrap();
        let every_session = estimate(
            "- code-reviewer: Reviews a diff for bugs.",
            ContentKind::Prose,
        );
        let when_used = estimate("\nReport real problems first.\n", ContentKind::Prose);
        assert_eq!(cost.before, before);
        assert_eq!(
            cost.after,
            Cost {
                every_session,
                when_used
            }
        );
        assert_eq!(
            cost.text,
            format!(
                "Every session ≈ {} → {every_session} (−{}) · When used ≈ {} → {when_used} (−{})",
                before.every_session,
                before.every_session - every_session,
                before.when_used,
                before.when_used - when_used
            )
        );
        assert!(plan.view("p".into()).changed);
        assert_eq!(read(&path), original);
    }

    #[test]
    fn a_plan_that_changes_nothing_is_not_changed_and_applying_it_leaves_the_file_alone() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let original = read(&path);
        let form = world.form(&id).unwrap();

        let plan = world.plan(&id, &form.draft, &form.base).unwrap();
        plan.apply(&world.writer()).unwrap();

        let view = plan.view("p".into());
        assert!(!view.changed);
        assert_eq!(view.files[0].added + view.files[0].removed, 0);
        assert_eq!(plan.cost.unwrap().text, "The cost stays the same");
        assert_eq!(read(&path), original);
    }

    #[test]
    fn planning_refuses_a_file_that_changed_since_the_editor_opened_it() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let form = world.form(&id).unwrap();
        let edited = format!("{}\nAdded elsewhere.\n", read(&path));
        fs::write(&path, &edited).unwrap();
        let draft = with_field(&form.draft, "model", text("opus"));

        let result = world.plan(&id, &draft, &form.base);

        assert_eq!(
            message_of(result),
            "code-reviewer.md changed on disk since you started editing; cancel and edit it again"
        );
        assert_eq!(read(&path), edited);
    }

    #[test]
    fn a_stale_base_is_a_conflict_before_the_drafts_errors_are_looked_at() {
        let world = world();
        let id = world.agent_id();
        let form = world.form(&id).unwrap();
        let invalid = with_field(&form.draft, "description", text(""));

        for base in ["", "not-a-fingerprint"] {
            let result = world.plan(&id, &invalid, base);

            assert_eq!(kind_of(result), ErrorKind::Conflict, "{base:?}");
        }
    }

    #[test]
    fn planning_an_invalid_draft_names_the_first_field_with_an_error() {
        let world = world();
        let id = world.agent_id();
        let form = world.form(&id).unwrap();
        let draft = with_field(&form.draft, "description", text(""));

        let error = world.plan(&id, &draft, &form.base).unwrap_err();

        assert_eq!(
            error,
            AppError::InvalidField {
                field: "description".into(),
                message: "Description is required".into(),
            }
        );
    }

    #[test]
    fn applying_conflicts_when_the_file_changed_after_the_plan_was_made() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let form = world.form(&id).unwrap();
        let plan = world
            .plan(
                &id,
                &with_field(&form.draft, "model", text("opus")),
                &form.base,
            )
            .unwrap();
        let edited = read(&path).replace("tools: Read, Grep, Glob", "tools: Read");
        fs::write(&path, &edited).unwrap();

        let result = plan.apply(&world.writer());

        assert_eq!(kind_of(result), ErrorKind::Conflict);
        assert_eq!(read(&path), edited);
    }

    #[test]
    fn applying_conflicts_when_the_file_was_deleted_after_the_plan_was_made() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let form = world.form(&id).unwrap();
        let plan = world
            .plan(
                &id,
                &with_field(&form.draft, "model", text("opus")),
                &form.base,
            )
            .unwrap();
        fs::remove_file(&path).unwrap();

        let result = plan.apply(&world.writer());

        assert_eq!(kind_of(result), ErrorKind::Conflict);
        assert!(!path.exists());
    }

    #[test]
    fn applying_a_plan_twice_conflicts_because_the_file_no_longer_holds_its_base() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let form = world.form(&id).unwrap();
        let plan = world
            .plan(
                &id,
                &with_field(&form.draft, "model", text("opus")),
                &form.base,
            )
            .unwrap();
        plan.apply(&world.writer()).unwrap();

        let result = plan.apply(&world.writer());

        assert_eq!(kind_of(result), ErrorKind::Conflict);
        assert!(read(&path).contains("model: opus\n"));
    }

    #[test]
    fn rows_of_unknown_ids_are_not_found_for_every_step() {
        let world = world();
        let draft = Draft::Text {
            text: String::new(),
        };

        for id in ["user/agent/nope", "nonsense", ""] {
            assert_eq!(kind_of(world.form(id)), ErrorKind::NotFound, "{id:?}");
            assert_eq!(
                kind_of(world.check(id, &draft)),
                ErrorKind::NotFound,
                "{id:?}"
            );
            assert_eq!(
                kind_of(world.plan(id, &draft, "")),
                ErrorKind::NotFound,
                "{id:?}"
            );
            assert!(world.blocked(id).is_some(), "{id:?}");
        }
    }

    #[test]
    fn a_draft_of_the_wrong_kind_for_the_row_is_refused() {
        let world = world();
        let id = world.agent_id();
        let form = world.form(&id).unwrap();
        let draft = Draft::Text { text: "x".into() };

        assert_eq!(kind_of(world.check(&id, &draft)), ErrorKind::Invalid);
        assert_eq!(
            kind_of(world.plan(&id, &draft, &form.base)),
            ErrorKind::Invalid
        );
    }

    #[test]
    fn managed_items_are_read_only_for_every_step_with_the_reason() {
        let world = world();
        let draft = Draft::Text {
            text: String::new(),
        };

        for id in [
            world.first_id_of(Source::Managed, ItemType::Settings),
            world.first_id_of(Source::Managed, ItemType::ClaudeMd),
        ] {
            let reason = "Managed by your organization; read-only";
            assert_eq!(message_of(world.form(&id)), reason, "{id}");
            assert_eq!(kind_of(world.form(&id)), ErrorKind::ReadOnly, "{id}");
            assert_eq!(
                kind_of(world.check(&id, &draft)),
                ErrorKind::ReadOnly,
                "{id}"
            );
            assert_eq!(
                kind_of(world.plan(&id, &draft, "")),
                ErrorKind::ReadOnly,
                "{id}"
            );
            assert_eq!(world.blocked(&id).as_deref(), Some(reason), "{id}");
        }
    }

    #[test]
    fn a_plugins_items_are_read_only_and_name_the_plugin() {
        let world = world();
        let source = Source::Plugin {
            id: PLUGIN_ID.into(),
        };
        let id = world.id_of(source, ItemType::Skill, "review-kit:pr-checklist");

        assert_eq!(kind_of(world.form(&id)), ErrorKind::ReadOnly);
        assert_eq!(
            world.blocked(&id).as_deref(),
            Some("Comes with the review-kit plugin; read-only")
        );
    }

    #[test]
    fn a_hook_is_an_entry_in_its_settings_file_and_not_edited_itself() {
        let world = world();
        let id = world.first_id_of(Source::User, ItemType::Hook);

        assert_eq!(kind_of(world.form(&id)), ErrorKind::ReadOnly);
        assert_eq!(
            world.blocked(&id).as_deref(),
            Some("It's an entry in settings.json; edit that file in Files mode")
        );
    }

    #[test]
    fn a_folder_row_has_no_text_to_edit() {
        let world = world();
        let folder = world.world.default_profile().dir().join("agents");
        let id = format!("folder:{}", folder.display());
        let draft = Draft::Text {
            text: String::new(),
        };

        assert_eq!(
            world.blocked(&id).as_deref(),
            Some("A folder has no text to edit")
        );
        assert_eq!(kind_of(world.form(&id)), ErrorKind::ReadOnly);
        assert_eq!(kind_of(world.check(&id, &draft)), ErrorKind::ReadOnly);
        assert_eq!(kind_of(world.plan(&id, &draft, "")), ErrorKind::ReadOnly);
    }

    #[test]
    fn an_editable_item_is_not_blocked() {
        let world = world();

        assert_eq!(world.blocked(&world.agent_id()), None);
    }

    #[test]
    fn a_file_in_a_read_only_location_is_refused_by_the_writers_policy() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let agents = world.world.default_profile().dir().join("agents");
        let writer = FileWriter::new(WritePolicy::new(vec![agents]));
        let draft = Draft::Text {
            text: String::new(),
        };

        let (form, plan) = world.with(&writer, |context| {
            (form(context, &id), plan(context, &id, &draft, ""))
        });

        let reason = format!("{} is in a read-only location", path.display());
        assert_eq!(message_of(form), reason);
        assert_eq!(kind_of(plan), ErrorKind::ReadOnly);
        assert_eq!(
            world.with(&writer, |context| blocked(context, &id)),
            Some(reason)
        );
    }

    #[test]
    fn when_the_writer_refuses_everything_no_row_can_be_edited() {
        let world = world();
        let id = world.agent_id();
        let writer = FileWriter::new(WritePolicy::refuse_all());
        let reason = "The real Claude Code files are read-only in this build";

        let blocked = world.with(&writer, |context| blocked(context, &id));
        let form = world.with(&writer, |context| form(context, &id));

        assert_eq!(blocked.as_deref(), Some(reason));
        assert_eq!(kind_of(form), ErrorKind::ReadOnly);
    }

    #[test]
    fn a_plan_made_before_the_writer_started_refusing_is_refused_when_applied() {
        let world = world();
        let id = world.agent_id();
        let path = world.path_of(&id);
        let original = read(&path);
        let form = world.form(&id).unwrap();
        let plan = world
            .plan(
                &id,
                &with_field(&form.draft, "model", text("opus")),
                &form.base,
            )
            .unwrap();

        let result = plan.apply(&FileWriter::new(WritePolicy::refuse_all()));

        assert_eq!(kind_of(result), ErrorKind::ReadOnly);
        assert_eq!(read(&path), original);
    }

    #[test]
    fn a_settings_file_is_edited_as_text_that_must_stay_valid_json() {
        let world = world();
        let id = world.first_id_of(Source::User, ItemType::Settings);
        let path = world.path_of(&id);
        let original = read(&path);
        let form = world.form(&id).unwrap();

        assert_eq!(
            form.draft,
            Draft::Text {
                text: original.clone()
            }
        );
        assert!(form.specs.is_empty());
        assert_eq!(form.title_field, None);

        let edited = original.replace("\"model\": \"opus\"", "\"model\": \"sonnet\"");
        let valid = Draft::Text {
            text: edited.clone(),
        };
        let broken = Draft::Text {
            text: edited.replace('{', ""),
        };

        assert!(world.check(&id, &valid).unwrap().errors.is_empty());
        let errors = world.check(&id, &broken).unwrap().errors;
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].field, "text");
        assert!(matches!(
            world.plan(&id, &broken, &form.base),
            Err(AppError::InvalidField { field, .. }) if field == "text"
        ));
        world
            .plan(&id, &valid, &form.base)
            .unwrap()
            .apply(&world.writer())
            .unwrap();
        assert_eq!(read(&path), edited);
    }

    #[test]
    fn an_imported_file_is_edited_as_plain_text_without_a_cost() {
        let world = world();
        let (id, path) = world.with(&world.writer(), |context| {
            let claude_md = context
                .detail
                .scan
                .items
                .iter()
                .find(|item| item.source == Source::User && item.item_type == ItemType::ClaudeMd)
                .unwrap();
            let path = claude_md.imports[0].path.clone();
            (file_id(&path), path)
        });
        let original = read(&path);
        let form = world.form(&id).unwrap();

        assert_eq!(form.title, "writing-style.md");
        assert_eq!(form.kind_label, "File");
        assert_eq!(form.check.cost, None);
        assert_eq!(
            form.draft,
            Draft::Text {
                text: original.clone()
            }
        );

        let edited = Draft::Text {
            text: format!("{original}Another line.\n"),
        };
        let plan = world.plan(&id, &edited, &form.base).unwrap();
        plan.apply(&world.writer()).unwrap();

        assert_eq!(plan.summary, "Save writing-style.md");
        assert_eq!(plan.cost, None);
        assert_eq!(read(&path), format!("{original}Another line.\n"));
    }

    #[test]
    fn a_form_serializes_with_the_names_the_page_reads() {
        let world = world();
        let id = world.agent_id();

        let json = serde_json::to_value(world.form(&id).unwrap()).unwrap();

        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "base",
                "check",
                "displayPath",
                "draft",
                "id",
                "kept",
                "kindLabel",
                "language",
                "specs",
                "title",
                "titleField"
            ]
        );
        assert_eq!(json["check"]["errors"], serde_json::json!([]));
        assert_eq!(json["check"]["cost"]["counted"], true);
        assert_eq!(json["draft"]["kind"], "markdown");
        assert_eq!(json["language"], "markdown");
    }

    fn language_of_file(world: &World, relative: &str) -> SourceLanguage {
        let path = world.world.default_profile().dir().join(relative);
        world.form(&file_id(&path)).unwrap().language
    }

    #[test]
    fn a_markdown_item_is_edited_with_markdown_colors() {
        let world = world();

        assert_eq!(
            world.form(&world.agent_id()).unwrap().language,
            SourceLanguage::Markdown
        );
    }

    #[test]
    fn a_settings_file_is_edited_without_syntax_colors() {
        let world = world();
        let id = world.first_id_of(Source::User, ItemType::Settings);

        assert_eq!(world.form(&id).unwrap().language, SourceLanguage::Plain);
    }

    #[test]
    fn files_are_colored_by_their_extension() {
        let world = world();

        for (relative, expected) in [
            (
                "skills/release-notes/scripts/collect.sh",
                SourceLanguage::Plain,
            ),
            ("skills/release-notes/template.md", SourceLanguage::Markdown),
        ] {
            assert_eq!(language_of_file(&world, relative), expected, "{relative}");
        }
    }

    #[test]
    fn a_markdown_item_with_broken_frontmatter_stays_markdown_while_edited_as_text() {
        let world = world();
        let id = world.agent_id();
        fs::write(world.path_of(&id), "---\nname: [unclosed\n---\nBody.\n").unwrap();

        let form = world.form(&id).unwrap();

        assert!(matches!(form.draft, Draft::Text { .. }));
        assert_eq!(form.language, SourceLanguage::Markdown);
    }

    #[test]
    fn an_unchanged_item_without_problems_starts_without_issues() {
        let world = world();
        let id = world.agent_id();

        let form = world.form(&id).unwrap();

        assert_eq!(form.check.issues, Vec::<Issue>::new());
    }

    #[test]
    fn the_check_warns_about_an_unknown_tool_the_draft_adds() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;
        let draft = with_field(&draft, "tools", list(&["Read", "Grepp"]));

        let check = world.check(&id, &draft).unwrap();

        assert_eq!(check.errors, Vec::<FieldError>::new());
        assert_eq!(
            check.issues,
            [Issue::new(
                Severity::Warning,
                Some("tools"),
                "Unknown tool “Grepp”"
            )]
        );
    }

    #[test]
    fn the_check_warns_about_a_broken_link_in_the_draft_with_ranges_in_the_drafts_body() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;
        let draft = with_body(&draft, "Read [the guide](docs/gone.md) first.");

        let check = world.check(&id, &draft).unwrap();

        assert_eq!(
            check.issues,
            [Issue {
                ranges: vec![TextRange { from: 17, to: 29 }],
                ..Issue::new(
                    Severity::Warning,
                    Some("body"),
                    "Broken reference: docs/gone.md doesn't exist (line 1)"
                )
            }]
        );
    }

    #[test]
    fn warnings_do_not_stop_a_plan() {
        let world = world();
        let id = world.agent_id();
        let form = world.form(&id).unwrap();
        let draft = with_field(&form.draft, "tools", list(&["Grepp"]));
        let draft = with_body(&draft, "See [the guide](docs/gone.md).");

        let plan = world.plan(&id, &draft, &form.base).unwrap();

        assert_eq!(plan.summary, "Save Code reviewer");
        assert!(plan.view("p".into()).changed);
    }

    #[test]
    fn errors_still_stop_a_plan_that_also_has_warnings() {
        let world = world();
        let id = world.agent_id();
        let form = world.form(&id).unwrap();
        let draft = with_field(&form.draft, "tools", list(&["Grepp"]));
        let draft = with_field(&draft, "description", text(""));

        let error = world.plan(&id, &draft, &form.base).unwrap_err();

        assert_eq!(
            error,
            AppError::InvalidField {
                field: "description".into(),
                message: "Description is required".into(),
            }
        );
    }

    fn paths_hint() -> Issue {
        Issue::new(
            Severity::Hint,
            Some("paths"),
            "Only rules use paths; Claude Code ignores it here",
        )
    }

    #[test]
    fn a_paths_hint_on_a_skill_lands_under_the_kept_paths_row_when_the_file_has_that_field() {
        let issues = [paths_hint()];
        let kind = EditKind::Markdown(ItemType::Skill);

        let (by_field, unplaced) = place(kind, "---\nname: a\npaths: docs\n---\nB\n", &issues);

        assert_eq!(
            by_field,
            BTreeMap::from([("paths".to_string(), vec![paths_hint()])])
        );
        assert_eq!(unplaced, Vec::<Issue>::new());
    }

    #[test]
    fn an_issue_about_a_field_the_form_does_not_show_is_unplaced() {
        let issues = [paths_hint()];
        let kind = EditKind::Markdown(ItemType::Skill);

        let (by_field, unplaced) = place(kind, "---\nname: a\n---\nB\n", &issues);

        assert_eq!(by_field, BTreeMap::new());
        assert_eq!(unplaced, [paths_hint()]);
    }

    #[test]
    fn issues_about_the_body_or_a_schema_field_are_placed_in_order_and_fieldless_ones_are_unplaced()
    {
        let body = |message: &str| Issue::new(Severity::Warning, Some("body"), message);
        let tools = Issue::new(Severity::Warning, Some("tools"), "Unknown tool “Nope”");
        let loose = Issue::new(Severity::Hint, None, "Loose");
        let issues = [body("first"), tools.clone(), body("second"), loose.clone()];
        let kind = EditKind::Markdown(ItemType::Agent);

        let (by_field, unplaced) = place(kind, "---\nname: a\n---\nB\n", &issues);

        assert_eq!(
            by_field,
            BTreeMap::from([
                ("body".to_string(), vec![body("first"), body("second")]),
                ("tools".to_string(), vec![tools]),
            ])
        );
        assert_eq!(unplaced, [loose]);
    }

    #[test]
    fn a_commands_name_issue_is_placed_under_the_kept_name_field() {
        let world = world();
        let id = world.id_of(Source::User, ItemType::Command, "standup");
        let path = world.path_of(&id);
        let text = read(&path).replacen("---\n", "---\nname: daily\n", 1);
        fs::write(&path, text).unwrap();

        let check = world.form(&id).unwrap().check;

        let name_issue = Issue::new(
            Severity::Warning,
            Some("name"),
            "The name “daily” differs from its file “standup.md”",
        );
        assert_eq!(
            check.by_field,
            BTreeMap::from([("name".to_string(), vec![name_issue])])
        );
        assert_eq!(check.unplaced, Vec::<Issue>::new());
    }

    #[test]
    fn a_commands_name_issue_is_unplaced_when_name_is_no_field_of_the_file() {
        let name_issue = Issue::new(Severity::Warning, Some("name"), "Differs");

        let (by_field, unplaced) = place(
            EditKind::Markdown(ItemType::Command),
            "---\ndescription: D\n---\nB\n",
            &[name_issue.clone()],
        );

        assert_eq!(by_field, BTreeMap::new());
        assert_eq!(unplaced, [name_issue]);
    }

    #[test]
    fn body_issues_of_a_check_are_listed_under_body() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;
        let draft = with_body(&draft, "Read [the guide](docs/gone.md) first.");

        let check = world.check(&id, &draft).unwrap();

        assert_eq!(
            check.by_field,
            BTreeMap::from([("body".to_string(), check.issues.clone())])
        );
        assert_eq!(check.issues.len(), 1);
        assert_eq!(check.unplaced, Vec::<Issue>::new());
    }

    #[test]
    fn by_field_and_unplaced_serialize_in_camel_case_and_only_when_not_empty() {
        let empty = DraftCheck {
            errors: Vec::new(),
            issues: Vec::new(),
            by_field: BTreeMap::new(),
            unplaced: Vec::new(),
            cost: None,
        };
        let placed = DraftCheck {
            by_field: BTreeMap::from([("paths".to_string(), vec![paths_hint()])]),
            unplaced: vec![paths_hint()],
            ..empty.clone()
        };
        let hint_json = serde_json::json!({
            "message": "Only rules use paths; Claude Code ignores it here",
            "severity": "hint",
            "field": "paths",
        });

        assert_eq!(
            serde_json::to_value(&empty).unwrap(),
            serde_json::json!({ "errors": [], "cost": null })
        );
        assert_eq!(
            serde_json::to_value(&placed).unwrap(),
            serde_json::json!({
                "errors": [],
                "byField": { "paths": [hint_json.clone()] },
                "unplaced": [hint_json],
                "cost": null,
            })
        );
    }

    #[test]
    fn a_check_serializes_its_issues_only_when_there_are_some() {
        let world = world();
        let id = world.agent_id();
        let draft = world.form(&id).unwrap().draft;

        let clean = serde_json::to_value(world.check(&id, &draft).unwrap()).unwrap();
        let flagged = serde_json::to_value(
            world
                .check(&id, &with_field(&draft, "tools", list(&["Grepp"])))
                .unwrap(),
        )
        .unwrap();

        assert_eq!(clean.get("issues"), None);
        assert_eq!(
            flagged["issues"],
            serde_json::json!([{
                "message": "Unknown tool “Grepp”",
                "severity": "warning",
                "field": "tools",
            }])
        );
    }
}
