//! Operations on whole files, each a plan reviewed like an edit (ADR 0015): New Item from a template per type,
//! New File in an owned folder, Duplicate, Move, Rename and Convert to Skill of an existing item, and Remove. `places` says
//! where items may go, `source` what an operation starts from, `names` which names are valid; the Tauri commands
//! are in `commands`.

pub mod commands;
mod names;
mod new_file;
mod new_item;
pub mod places;
mod remove;
#[cfg(test)]
mod remove_tests;
mod source;
mod transfer;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use super::draft::FieldError;
use super::plan::Landing;
use super::writer::FileWriter;
use crate::detail::DetailContext;
use crate::environment::profiles::tildify;
use crate::environment::selection::Selection;
use crate::environment::{EnvItem, Environment};
use crate::error::{AppError, AppResult};
use crate::list::file_id;
use crate::navigation::{GoToItem, go_to_item};
use crate::scan::ItemType;
use crate::store::ui::{SidebarMode, SidebarSelection};
use places::{Place, Places};

pub use new_file::{NewFileForm, NewFileRequest};
pub use new_item::{NewItemForm, NewItemHint, NewItemRequest, TypeChoice};
pub use transfer::{Operation, TransferForm, TransferRequest, offered};

/// What an operation reads: the open environment, the writer's policy and the places items may go.
pub struct OpsContext<'a> {
    pub detail: &'a DetailContext<'a>,
    pub writer: &'a FileWriter,
    pub places: &'a Places,
}

impl OpsContext<'_> {
    fn display(&self, path: &Path) -> String {
        tildify(self.detail.paths.home(), path)
    }

    /// Where the result of the plan `summary` shows: the file and the environment of `place`.
    fn landing(&self, path: &Path, place: &Place, summary: &str) -> Landing {
        let environment = place.environment(self.places.selection());
        Landing {
            path: path.to_path_buf(),
            profile: environment.profile,
            project: environment.project,
            label: place.label.clone(),
            in_current: false,
            message: String::new(),
        }
        .judged(self.places.selection(), summary)
    }
}

impl Landing {
    /// Judged against the environment `open`: whether it lists the result, and the toast for the plan `summary`.
    pub fn judged(self, open: &Selection, summary: &str) -> Self {
        let in_current = self.profile == open.profile && self.project == open.project;
        let message = if in_current || summary.contains(&self.label) {
            summary.to_string()
        } else {
            format!("{summary} in {}", self.label)
        };
        Self {
            in_current,
            message,
            ..self
        }
    }

    /// Where an applied plan's result shows, judged against the environment open now.
    pub fn after_apply(landing: Option<Self>, open: &Selection, summary: &str) -> AppResult<Self> {
        landing
            .map(|landing| landing.judged(open, summary))
            .ok_or_else(|| AppError::Internal("The plan has no place to show".into()))
    }
}

/// The row that shows the file at `path` in `environment`: its item as Go To selects it, else its file row in
/// Files mode beside the environment.
pub fn landing_row(environment: &Environment, path: &Path) -> LandingRow {
    match environment
        .items
        .iter()
        .find(|item| item.path.as_deref() == Some(path))
    {
        Some(item) => LandingRow::Item {
            item: go_to_item(item, false),
        },
        None => LandingRow::File {
            mode: SidebarMode::Files,
            sidebar: SidebarSelection::Environment,
            selected: file_id(path),
        },
    }
}

/// Where the page goes to show what an operation made.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum LandingRow {
    /// The item the file holds, selected as Go To selects it.
    Item { item: GoToItem },
    /// The file's row in that mode and sidebar.
    File {
        mode: SidebarMode,
        sidebar: SidebarSelection,
        selected: String,
    },
}

/// What a sheet shows while the owner types: the file it would make, what blocks it and what to know.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct OperationCheck {
    /// `~/.claude/skills/release-summary/SKILL.md`; none while the name is missing.
    pub target: Option<String>,
    /// Each blocks the operation; `field` is `name`, `description`, `paths` or `place`.
    pub errors: Vec<FieldError>,
    /// Doesn't block: another item of the same type and name elsewhere.
    pub warning: Option<String>,
}

impl OperationCheck {
    fn error(&mut self, field: &str, message: impl Into<String>) {
        self.errors.push(FieldError::new(field, message));
    }

    /// The first error as `invalid` with its field, for a plan asked for despite it.
    fn refuse(&self) -> AppResult<()> {
        match self.errors.first() {
            Some(error) => Err(AppError::InvalidField {
                field: error.field.clone(),
                message: error.message.clone(),
            }),
            None => Ok(()),
        }
    }

    /// Blocks when something is at `path` already, or the writer may not write there.
    fn target_free(&mut self, context: &OpsContext, field: &str, path: &Path) {
        if std::fs::symlink_metadata(path).is_ok() {
            self.error(field, format!("{} already exists", context.display(path)));
        } else if let Err(e) = context.writer.check(path) {
            self.error("place", e.to_string());
        }
    }
}

/// The warning for an item of `item_type` named `name` when the environment has one elsewhere (other than
/// `except`).
fn same_name_elsewhere(
    context: &OpsContext,
    item_type: ItemType,
    name: &str,
    except: Option<&str>,
) -> Option<String> {
    let found: Vec<&EnvItem> = context
        .detail
        .environment
        .items
        .iter()
        .filter(|item| item.item_type == item_type && Some(item.id.as_str()) != except)
        .filter(|item| short_name(&item.slug) == name)
        .collect();
    let first = found.first()?;
    let label = crate::scan::type_info(item_type).label.to_lowercase();
    Some(format!(
        "A {label} named {name} is in {} already; Claude Code uses only one of them",
        first.source_label
    ))
}

/// A slug without a plugin's namespace, folders or `.md`.
fn short_name(slug: &str) -> &str {
    let name = slug.rsplit(':').next().unwrap_or(slug);
    let name = name.rsplit('/').next().unwrap_or(name);
    name.strip_suffix(".md").unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};

    use super::places::{PlaceKind, PlaceRef};
    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::edits::plan::Plan;
    use crate::edits::writer::{FileChange, WritePolicy};
    use crate::environment::profiles;
    use crate::environment::selection::Selection;
    use crate::error::ErrorKind;
    use crate::list::file_id;
    use crate::scan::Source;
    use crate::test_support::demo::{DemoWorld, seed};
    use crate::test_support::listed_environment;
    use crate::test_support::temp_config_dir;

    const CORE: u32 = 16_000;
    const SLUG_RULE: &str = "Lowercase letters, digits and hyphens only";

    pub(super) type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;

    #[derive(Clone, Copy)]
    pub(super) enum Project {
        Without,
        Northwind,
    }

    /// The demo world in a temp folder, the real writer with the app's policy, and the open selection; every
    /// call scans the world again, so it sees what earlier plans wrote.
    pub(super) struct Lab {
        _dir: tempfile::TempDir,
        pub(super) world: DemoWorld,
        pub(super) selection: Selection,
        pub(super) writer: FileWriter,
    }

    pub(super) fn lab_in(project: Project) -> Lab {
        let dir = temp_config_dir();
        let world = seed(dir.path()).unwrap();
        let profiles = profiles::discover(world.paths(), &world.recents().profiles);
        let writer = FileWriter::new(WritePolicy::for_paths(world.paths(), &profiles));
        let project = match project {
            Project::Without => None,
            Project::Northwind => Some(world.northwind()),
        };
        let selection = Selection {
            profile: world.default_profile().dir().to_path_buf(),
            project,
        };
        Lab {
            _dir: dir,
            world,
            selection,
            writer,
        }
    }

    pub(super) fn lab() -> Lab {
        lab_in(Project::Without)
    }

    fn place(kind: PlaceKind, root: PathBuf) -> PlaceRef {
        PlaceRef { kind, root }
    }

    fn new_item_request(
        item_type: ItemType,
        place: PlaceRef,
        name: &str,
        description: &str,
    ) -> NewItemRequest {
        NewItemRequest {
            item_type,
            place,
            name: name.into(),
            description: description.into(),
            paths: Vec::new(),
        }
    }

    fn transfer_request(
        operation: Operation,
        id: &str,
        place: Option<PlaceRef>,
        name: &str,
    ) -> TransferRequest {
        TransferRequest {
            operation,
            id: id.into(),
            place,
            name: name.into(),
        }
    }

    pub(super) fn folder_row(path: &Path) -> String {
        format!("folder:{}", path.display())
    }

    fn problems(check: &OperationCheck) -> Vec<(&str, &str)> {
        check
            .errors
            .iter()
            .map(|error| (error.field.as_str(), error.message.as_str()))
            .collect()
    }

    pub(super) fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub(super) fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    fn is_empty_dir(path: &Path) -> bool {
        path.is_dir() && fs::read_dir(path).unwrap().next().is_none()
    }

    /// Every file, folder and link below `root` by relative path; folders have no content, links hold their target.
    pub(super) fn snapshot(root: &Path) -> Snapshot {
        fn walk(root: &Path, dir: &Path, into: &mut Snapshot) {
            for entry in fs::read_dir(dir).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let kind = entry.file_type().unwrap();
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                if kind.is_symlink() {
                    let target = fs::read_link(&path).unwrap();
                    into.insert(
                        relative,
                        Some(target.to_string_lossy().into_owned().into_bytes()),
                    );
                } else if kind.is_dir() {
                    into.insert(relative, None);
                    walk(root, &path, into);
                } else {
                    into.insert(relative, Some(fs::read(&path).unwrap()));
                }
            }
        }
        let mut found = Snapshot::new();
        walk(root, root, &mut found);
        found
    }

    /// `before` with everything below `from` also below `to`, except the `skip`ped files.
    fn with_copy(before: &Snapshot, from: &str, to: &str, skip: &[&str]) -> Snapshot {
        let mut after = before.clone();
        for (path, content) in before {
            if let Ok(rest) = path.strip_prefix(from)
                && !skip.iter().any(|name| rest == Path::new(name))
            {
                let target = if rest.as_os_str().is_empty() {
                    PathBuf::from(to)
                } else {
                    Path::new(to).join(rest)
                };
                after.insert(target, content.clone());
            }
        }
        after
    }

    /// `with_copy`, then nothing left below `from`.
    fn with_move(before: &Snapshot, from: &str, to: &str, skip: &[&str]) -> Snapshot {
        let mut after = with_copy(before, from, to, skip);
        after.retain(|path, _| path.strip_prefix(from).is_err());
        after
    }

    fn with_folders(mut snapshot: Snapshot, folders: &[&str]) -> Snapshot {
        for folder in folders {
            snapshot.insert(PathBuf::from(folder), None);
        }
        snapshot
    }

    impl Lab {
        pub(super) fn profile_dir(&self) -> PathBuf {
            self.world.default_profile().dir().to_path_buf()
        }

        fn work_dir(&self) -> PathBuf {
            self.world.work_profile().dir().to_path_buf()
        }

        fn user(&self) -> PlaceRef {
            place(PlaceKind::User, self.profile_dir())
        }

        fn work(&self) -> PlaceRef {
            place(PlaceKind::User, self.work_dir())
        }

        pub(super) fn display(&self, path: &Path) -> String {
            tildify(self.world.paths().home(), path)
        }

        pub(super) fn everything(&self) -> Snapshot {
            snapshot(self.world.root())
        }

        /// A project folder with no files, open in the lab.
        fn fresh_project(&mut self) -> PathBuf {
            let root = self.world.projects_dir().join("fresh-app");
            fs::create_dir_all(&root).unwrap();
            self.selection.project = Some(root.clone());
            root
        }

        pub(super) fn with_paths<R>(
            &self,
            paths: &ClaudePaths,
            writer: &FileWriter,
            run: impl FnOnce(&OpsContext) -> R,
        ) -> R {
            let state = listed_environment(self.world.paths(), self.selection.clone());
            let recents = self.world.recents();
            state.with_scan(self.world.paths(), CORE, |environment, scan, selection| {
                let places = Places::new(
                    profiles::discover(paths, &recents.profiles),
                    &recents.projects,
                    selection,
                );
                run(&OpsContext {
                    detail: &DetailContext {
                        paths,
                        selection,
                        environment: &environment,
                        scan,
                    },
                    writer,
                    places: &places,
                })
            })
        }

        pub(super) fn with<R>(&self, run: impl FnOnce(&OpsContext) -> R) -> R {
            self.with_paths(self.world.paths(), &self.writer, run)
        }

        pub(super) fn id_where(&self, pick: impl Fn(&EnvItem) -> bool) -> String {
            self.with(|context| {
                context
                    .detail
                    .environment
                    .items
                    .iter()
                    .find(|item| pick(item))
                    .map(|item| item.id.clone())
                    .expect("a matching item")
            })
        }

        pub(super) fn id_of(&self, source: Source, item_type: ItemType, slug: &str) -> String {
            self.id_where(|item| {
                item.source == source && item.item_type == item_type && item.slug == slug
            })
        }

        pub(super) fn id_at(&self, path: &Path) -> String {
            self.id_where(|item| item.path.as_deref() == Some(path))
        }

        pub(super) fn name_of(&self, id: &str) -> String {
            self.with(|context| {
                context
                    .detail
                    .environment
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| item.name.clone())
                    .expect("a matching item")
            })
        }

        fn label_of(&self, place: &PlaceRef) -> String {
            self.with(|context| {
                context
                    .places
                    .infos(context.detail.paths)
                    .into_iter()
                    .find(|info| info.place == *place)
                    .map(|info| info.label)
                    .expect("a listed place")
            })
        }

        fn check_new_item(&self, request: &NewItemRequest) -> OperationCheck {
            self.with(|context| new_item::check(context, request))
                .unwrap()
        }

        fn plan_new_item(&self, request: &NewItemRequest) -> AppResult<(Plan, Landing)> {
            self.with(|context| new_item::plan(context, request))
        }

        fn check_new_file(&self, row: &str, name: &str) -> OperationCheck {
            let request = NewFileRequest {
                row: row.into(),
                name: name.into(),
            };
            self.with(|context| new_file::check(context, &request))
                .unwrap()
        }

        fn plan_new_file(&self, row: &str, name: &str) -> AppResult<(Plan, Landing)> {
            let request = NewFileRequest {
                row: row.into(),
                name: name.into(),
            };
            self.with(|context| new_file::plan(context, &request))
        }

        fn transfer_form(&self, operation: Operation, id: &str) -> AppResult<TransferForm> {
            self.with(|context| transfer::form(context, operation, id))
        }

        fn check_transfer(&self, request: &TransferRequest) -> OperationCheck {
            self.with(|context| transfer::check(context, request))
                .unwrap()
        }

        fn plan_transfer(&self, request: &TransferRequest) -> AppResult<(Plan, Landing)> {
            self.with(|context| transfer::plan(context, request))
        }

        pub(super) fn plan_removal(&self, id: &str) -> AppResult<Plan> {
            self.with(|context| remove::plan(context, id))
        }

        pub(super) fn plan_plugin_removal(&self, id: &str) -> AppResult<Plan> {
            self.with(|context| remove::plugin::plan(context, id))
        }

        fn apply(&self, planned: AppResult<(Plan, Landing)>) -> Landing {
            let (plan, landing) = planned.expect("a plan");
            plan.apply(&self.writer).expect("applied");
            landing
        }

        /// Duplicates the row as its sheet proposes.
        fn duplicate(&self, id: &str) -> (String, Landing) {
            let form = self.transfer_form(Operation::Duplicate, id).unwrap();
            let request = transfer_request(Operation::Duplicate, id, form.place, &form.name);
            (form.name, self.apply(self.plan_transfer(&request)))
        }
    }

    // places

    #[test]
    fn only_the_places_rust_listed_are_accepted() {
        let lab = lab_in(Project::Northwind);
        let stranger = lab.world.root().join("elsewhere");

        lab.with(|context| {
            for place in [
                place(PlaceKind::User, stranger.clone()),
                place(PlaceKind::Project, stranger.clone()),
                place(PlaceKind::ProjectLocal, stranger.clone()),
                place(PlaceKind::User, lab.world.northwind()),
                place(PlaceKind::Project, lab.profile_dir()),
            ] {
                let refused = context.places.resolve(context.detail.paths, &place);
                assert_eq!(refused.unwrap_err().kind(), ErrorKind::Invalid, "{place:?}");
            }
            for known in [
                lab.user(),
                lab.work(),
                place(PlaceKind::Project, lab.world.northwind()),
                place(PlaceKind::ProjectLocal, lab.world.acme()),
            ] {
                let found = context.places.resolve(context.detail.paths, &known);
                assert_eq!(found.unwrap().reference(), known);
            }
        });
    }

    #[test]
    fn the_places_list_each_profile_and_each_project_with_its_only_you_variant() {
        let lab = lab_in(Project::Northwind);
        let (northwind, acme) = (lab.world.northwind(), lab.world.acme());

        let infos = lab.with(|context| context.places.infos(context.detail.paths));

        let projects: Vec<(PlaceKind, PathBuf, bool, bool)> = infos
            .iter()
            .filter(|info| info.place.kind != PlaceKind::User)
            .map(|info| {
                (
                    info.place.kind,
                    info.place.root.clone(),
                    info.current,
                    info.claude_md_only,
                )
            })
            .collect();
        assert_eq!(
            projects,
            [
                (PlaceKind::Project, northwind.clone(), true, false),
                (PlaceKind::ProjectLocal, northwind, true, true),
                (PlaceKind::Project, acme.clone(), false, false),
                (PlaceKind::ProjectLocal, acme, false, true),
            ]
        );
        let users: Vec<(PathBuf, bool, String)> = infos
            .iter()
            .filter(|info| info.place.kind == PlaceKind::User)
            .map(|info| {
                (
                    info.place.root.clone(),
                    info.current,
                    info.display_path.clone(),
                )
            })
            .collect();
        assert_eq!(
            users.first(),
            Some(&(lab.profile_dir(), true, "~/.claude".to_string()))
        );
        assert!(users.contains(&(lab.work_dir(), false, "~/.claude-work".to_string())));
        for info in &infos {
            let prefix = match info.place.kind {
                PlaceKind::User => "User · ",
                PlaceKind::Project => "Project · ",
                PlaceKind::ProjectLocal => "Project (Only You) · ",
            };
            assert!(info.label.starts_with(prefix), "{}", info.label);
        }
    }

    #[test]
    fn each_type_has_its_folder_in_a_place_and_project_only_you_takes_only_claude_md() {
        let lab = lab_in(Project::Northwind);
        let profile = lab.profile_dir();
        let project = lab.world.northwind();

        lab.with(|context| {
            let paths = context.detail.paths;
            let resolve = |kind, root: &Path| {
                context
                    .places
                    .resolve(paths, &place(kind, root.to_path_buf()))
                    .unwrap()
            };
            let user = resolve(PlaceKind::User, &profile);
            let shared = resolve(PlaceKind::Project, &project);
            let local = resolve(PlaceKind::ProjectLocal, &project);
            for (item_type, folder) in [
                (ItemType::Skill, "skills"),
                (ItemType::Agent, "agents"),
                (ItemType::Rule, "rules"),
                (ItemType::OutputStyle, "output-styles"),
                (ItemType::Command, "commands"),
            ] {
                assert_eq!(
                    user.type_dir(item_type),
                    Some(profile.join(folder)),
                    "{folder}"
                );
                assert_eq!(
                    shared.type_dir(item_type),
                    Some(project.join(".claude").join(folder)),
                    "{folder}"
                );
                assert_eq!(local.type_dir(item_type), None, "{folder}");
                assert!(user.takes(item_type) && shared.takes(item_type), "{folder}");
                assert!(!local.takes(item_type), "{folder}");
            }
            for item_type in [
                ItemType::Hook,
                ItemType::McpServer,
                ItemType::Settings,
                ItemType::MemoryNote,
            ] {
                assert!(
                    !user.takes(item_type) && !shared.takes(item_type) && !local.takes(item_type),
                    "{item_type:?}"
                );
            }
            assert_eq!(user.claude_md(), Some(profile.join("CLAUDE.md")));
            assert_eq!(shared.claude_md(), Some(project.join("CLAUDE.md")));
            assert_eq!(local.claude_md(), Some(project.join("CLAUDE.local.md")));
            assert!(local.takes(ItemType::ClaudeMd));
        });
    }

    #[test]
    fn an_items_source_names_the_place_the_owner_keeps_it_in() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };

        lab.with(|context| {
            for (source, expected) in [
                (Source::User, Some(lab.user())),
                (
                    Source::Project,
                    Some(place(PlaceKind::Project, northwind.clone())),
                ),
                (
                    Source::ProjectLocal,
                    Some(place(PlaceKind::ProjectLocal, northwind.clone())),
                ),
                (Source::Managed, None),
                (Source::Synced, None),
                (Source::Memory, None),
                (plugin.clone(), None),
                (Source::Connectors, None),
            ] {
                let found = context.places.of_source(context.detail.paths, &source);
                assert_eq!(
                    found.map(|found| found.reference()),
                    expected,
                    "{}",
                    source.key()
                );
            }
        });
    }

    #[test]
    fn without_an_open_project_no_project_place_belongs_to_an_item() {
        let lab = lab();

        lab.with(|context| {
            for source in [Source::Project, Source::ProjectLocal] {
                let found = context.places.of_source(context.detail.paths, &source);
                assert!(found.is_none(), "{}", source.key());
            }
        });
    }

    // New Item

    #[test]
    fn a_new_skill_gets_its_own_folder_and_the_template() {
        let lab = lab();
        let request = new_item_request(
            ItemType::Skill,
            lab.user(),
            "release-summary",
            "Drafts a summary of each release",
        );

        let landing = lab.apply(lab.plan_new_item(&request));

        let path = lab.profile_dir().join("skills/release-summary/SKILL.md");
        assert_eq!(
            read(&path),
            "---\nname: release-summary\ndescription: Drafts a summary of each release\n---\n\n# Release summary\n\nWhat Claude does when it uses this skill, step by step.\n"
        );
        assert_eq!(
            landing,
            Landing {
                path,
                profile: lab.profile_dir(),
                project: None,
                label: lab.label_of(&lab.user()),
                in_current: true,
                message: "New skill release-summary".into(),
            }
        );
    }

    #[test]
    fn a_new_agent_is_a_file_with_its_name_and_description() {
        let lab = lab();
        let request = new_item_request(
            ItemType::Agent,
            lab.user(),
            "log-triager",
            "Sorts incoming log lines by severity",
        );

        lab.apply(lab.plan_new_item(&request));

        assert_eq!(
            read(&lab.profile_dir().join("agents/log-triager.md")),
            "---\nname: log-triager\ndescription: Sorts incoming log lines by severity\n---\n\nDescribe the agent's role, what it looks at and what it reports back.\n"
        );
    }

    #[test]
    fn a_new_rule_without_paths_has_no_frontmatter_and_ignores_a_typed_md() {
        let lab = lab();
        let request = new_item_request(ItemType::Rule, lab.user(), "error-handling.md", "");

        lab.apply(lab.plan_new_item(&request));

        assert_eq!(
            read(&lab.profile_dir().join("rules/error-handling.md")),
            "# Error handling\n\n- What Claude should do.\n"
        );
        assert!(
            !lab.profile_dir()
                .join("rules/error-handling.md.md")
                .exists()
        );
    }

    #[test]
    fn a_new_rule_with_paths_reads_back_with_them() {
        let lab = lab();
        let request = NewItemRequest {
            paths: vec!["src/**/*.rs".into(), "tests/**".into()],
            ..new_item_request(ItemType::Rule, lab.user(), "test-layout", "")
        };

        lab.apply(lab.plan_new_item(&request));

        let path = lab.profile_dir().join("rules/test-layout.md");
        let text = read(&path);
        assert!(text.starts_with("---\n"), "{text}");
        assert!(
            text.ends_with("---\n\n# Test layout\n\n- What Claude should do.\n"),
            "{text}"
        );
        let globs = lab.with(|context| {
            context
                .detail
                .environment
                .items
                .iter()
                .find(|item| item.path.as_deref() == Some(path.as_path()))
                .map(|item| item.paths.clone())
        });
        assert_eq!(
            globs,
            Some(vec!["src/**/*.rs".to_string(), "tests/**".to_string()])
        );
    }

    #[test]
    fn a_new_output_style_names_itself_in_its_frontmatter() {
        let lab = lab();
        let request = new_item_request(ItemType::OutputStyle, lab.user(), "terse", "");

        lab.apply(lab.plan_new_item(&request));

        assert_eq!(
            read(&lab.profile_dir().join("output-styles/terse.md")),
            "---\nname: terse\n---\n\n# Terse\n\nHow Claude should write its answers.\n"
        );
    }

    #[test]
    fn a_new_claude_md_is_the_places_file_and_project_only_you_makes_claude_local_md() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let template = "# Instructions\n\n- What Claude should know in every session.\n";

        for (kind, file) in [
            (PlaceKind::Project, "CLAUDE.md"),
            (PlaceKind::ProjectLocal, "CLAUDE.local.md"),
        ] {
            let request = new_item_request(
                ItemType::ClaudeMd,
                place(kind, project.clone()),
                "ignored",
                "",
            );

            let landing = lab.apply(lab.plan_new_item(&request));

            assert_eq!(read(&project.join(file)), template, "{file}");
            assert_eq!(landing.path, project.join(file), "{file}");
            assert!(landing.in_current, "{file}");
        }
    }

    #[test]
    fn a_new_claude_md_in_another_profile_shows_only_after_switching_to_it() {
        let lab = lab();
        let target = lab.work_dir().join("CLAUDE.md");
        fs::remove_file(&target).unwrap();
        let request = new_item_request(ItemType::ClaudeMd, lab.work(), "", "");

        let landing = lab.apply(lab.plan_new_item(&request));

        assert_eq!(
            read(&target),
            "# Instructions\n\n- What Claude should know in every session.\n"
        );
        assert!(!landing.in_current);
    }

    #[test]
    fn a_new_item_in_a_project_creates_the_dot_claude_folders() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let shared = place(PlaceKind::Project, project.clone());

        let skill = lab.apply(lab.plan_new_item(&new_item_request(
            ItemType::Skill,
            shared.clone(),
            "deploy-check",
            "Checks a deploy",
        )));
        let rule =
            lab.apply(lab.plan_new_item(&new_item_request(ItemType::Rule, shared, "naming", "")));

        assert_eq!(
            skill.path,
            project.join(".claude/skills/deploy-check/SKILL.md")
        );
        assert_eq!(rule.path, project.join(".claude/rules/naming.md"));
        assert!(skill.path.is_file() && rule.path.is_file());
        assert!(skill.in_current && rule.in_current);
        assert_eq!(skill.project, Some(project));
    }

    #[test]
    fn a_result_shows_in_the_environment_of_its_place() {
        let lab = lab_in(Project::Northwind);
        let (northwind, acme) = (lab.world.northwind(), lab.world.acme());
        let profile = lab.profile_dir();

        for (target, folder, expected_profile, expected_project, in_current) in [
            (
                lab.user(),
                profile.clone(),
                profile.clone(),
                Some(northwind.clone()),
                true,
            ),
            (
                lab.work(),
                lab.work_dir(),
                lab.work_dir(),
                Some(northwind.clone()),
                false,
            ),
            (
                place(PlaceKind::Project, northwind.clone()),
                northwind.join(".claude"),
                profile.clone(),
                Some(northwind.clone()),
                true,
            ),
            (
                place(PlaceKind::Project, acme.clone()),
                acme.join(".claude"),
                profile.clone(),
                Some(acme.clone()),
                false,
            ),
        ] {
            let request =
                new_item_request(ItemType::Skill, target.clone(), "landing-demo", "Lands");

            let (_, landing) = lab.plan_new_item(&request).unwrap();

            let label = lab.label_of(&target);
            let message = if in_current {
                "New skill landing-demo".to_string()
            } else {
                format!("New skill landing-demo in {label}")
            };
            let expected = Landing {
                path: folder.join("skills/landing-demo/SKILL.md"),
                profile: expected_profile,
                project: expected_project,
                label,
                in_current,
                message,
            };
            assert_eq!(landing, expected, "{target:?}");
        }
    }

    #[test]
    fn the_review_of_a_new_item_is_one_new_file() {
        let lab = lab();
        let request = new_item_request(ItemType::Skill, lab.user(), "release-summary", "Drafts");

        let (plan, _) = lab.plan_new_item(&request).unwrap();

        let view = plan.view("plan-1".into());
        assert_eq!(view.summary, "New skill release-summary");
        assert!(view.changed);
        assert_eq!(view.files.len(), 1);
        assert_eq!(
            view.files[0].display_path,
            "~/.claude/skills/release-summary/SKILL.md"
        );
        assert_eq!(view.files[0].note.as_deref(), Some("New file"));
        assert_eq!(view.files[0].removed, 0);
        assert_eq!(view.files[0].added, 8);
    }

    #[test]
    fn the_summary_of_a_new_claude_md_names_its_place() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let local = place(PlaceKind::ProjectLocal, project);
        let request = new_item_request(ItemType::ClaudeMd, local.clone(), "", "");

        let (plan, _) = lab.plan_new_item(&request).unwrap();

        assert_eq!(
            plan.summary,
            format!("New CLAUDE.md file in {}", lab.label_of(&local))
        );
    }

    #[test]
    fn checking_and_planning_a_new_item_write_nothing() {
        let lab = lab_in(Project::Northwind);
        let before = lab.everything();
        let request = new_item_request(ItemType::Skill, lab.user(), "release-summary", "Drafts");

        lab.check_new_item(&request);
        lab.plan_new_item(&request).unwrap();
        lab.with(|context| new_item::form(context, &NewItemHint::default()))
            .unwrap();

        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn the_check_of_a_valid_item_names_its_target_and_blocks_nothing() {
        let lab = lab();

        for (item_type, name, target) in [
            (
                ItemType::Skill,
                "release-summary",
                "~/.claude/skills/release-summary/SKILL.md",
            ),
            (
                ItemType::Agent,
                "log-triager",
                "~/.claude/agents/log-triager.md",
            ),
            (
                ItemType::Rule,
                "testing-notes",
                "~/.claude/rules/testing-notes.md",
            ),
            (
                ItemType::Rule,
                "Testing Notes.md",
                "~/.claude/rules/Testing Notes.md",
            ),
            (
                ItemType::OutputStyle,
                "terse",
                "~/.claude/output-styles/terse.md",
            ),
        ] {
            let request = new_item_request(item_type, lab.user(), name, "Does a thing");

            let check = lab.check_new_item(&request);

            assert_eq!(
                check,
                OperationCheck {
                    target: Some(target.into()),
                    errors: Vec::new(),
                    warning: None,
                },
                "{name}"
            );
        }
    }

    #[test]
    fn a_missing_name_leaves_the_target_out() {
        let lab = lab();

        let check = lab.check_new_item(&new_item_request(
            ItemType::Skill,
            lab.user(),
            "",
            "Does a thing",
        ));

        assert_eq!(
            check,
            OperationCheck {
                target: None,
                errors: vec![FieldError::new("name", "Name is required")],
                warning: None,
            }
        );
    }

    #[test]
    fn skill_agent_rule_and_output_style_names_are_checked_by_their_own_rules() {
        let lab = lab();
        let too_long = "a".repeat(65);

        for (item_type, name, expected) in [
            (ItemType::Skill, "Release", Some(SLUG_RULE)),
            (ItemType::Skill, "two words", Some(SLUG_RULE)),
            (ItemType::Skill, "release-notes.md", Some(SLUG_RULE)),
            (
                ItemType::Skill,
                too_long.as_str(),
                Some("At most 64 characters"),
            ),
            (ItemType::Agent, "Log Triager", Some(SLUG_RULE)),
            (
                ItemType::Agent,
                too_long.as_str(),
                Some("At most 64 characters"),
            ),
            (ItemType::Rule, "a/b", Some("A name without / or :")),
            (ItemType::Rule, "a:b", Some("A name without / or :")),
            (
                ItemType::Rule,
                ".hidden",
                Some("A name that doesn't start with a dot"),
            ),
            (ItemType::OutputStyle, "a/b", Some("A name without / or :")),
            (ItemType::Rule, "Two Words", None),
        ] {
            let request = new_item_request(item_type, lab.user(), name, "Does a thing");

            let check = lab.check_new_item(&request);

            let expected: Vec<(&str, &str)> = expected
                .map(|message| ("name", message))
                .into_iter()
                .collect();
            assert_eq!(problems(&check), expected, "{item_type:?} {name}");
        }
    }

    #[test]
    fn a_skill_and_an_agent_need_a_description_and_a_rule_does_not() {
        let lab = lab();

        for (item_type, name, needs) in [
            (ItemType::Skill, "release-summary", true),
            (ItemType::Agent, "log-triager", true),
            (ItemType::Rule, "naming", false),
            (ItemType::OutputStyle, "terse", false),
        ] {
            let check = lab.check_new_item(&new_item_request(item_type, lab.user(), name, "  "));

            assert_eq!(
                problems(&check).contains(&("description", "Description is required")),
                needs,
                "{item_type:?}"
            );
            assert!(
                check
                    .errors
                    .iter()
                    .all(|error| error.field == "description"),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn a_description_over_the_limit_is_refused_on_its_own_field() {
        let lab = lab();
        let request = new_item_request(
            ItemType::Skill,
            lab.user(),
            "release-summary",
            &"d".repeat(1025),
        );

        let check = lab.check_new_item(&request);

        let fields: Vec<&str> = check
            .errors
            .iter()
            .map(|error| error.field.as_str())
            .collect();
        assert_eq!(fields, ["description"]);
        assert_eq!(
            lab.plan_new_item(&request).unwrap_err().kind(),
            ErrorKind::Invalid
        );
    }

    #[test]
    fn an_existing_item_of_the_same_name_blocks_a_new_one_and_nothing_is_replaced() {
        let lab = lab();
        let profile = lab.profile_dir();
        fs::create_dir_all(profile.join("skills/empty-skill")).unwrap();
        symlink(
            lab.world.root().join("nowhere.md"),
            profile.join("rules/dangling.md"),
        )
        .unwrap();
        let before = lab.everything();

        for (item_type, name, shown) in [
            (
                ItemType::Skill,
                "release-notes",
                "~/.claude/skills/release-notes",
            ),
            (
                ItemType::Skill,
                "empty-skill",
                "~/.claude/skills/empty-skill",
            ),
            (
                ItemType::Agent,
                "code-reviewer",
                "~/.claude/agents/code-reviewer.md",
            ),
            (
                ItemType::Rule,
                "typescript",
                "~/.claude/rules/typescript.md",
            ),
            (
                ItemType::Rule,
                "typescript.md",
                "~/.claude/rules/typescript.md",
            ),
            (ItemType::Rule, "dangling", "~/.claude/rules/dangling.md"),
            (
                ItemType::OutputStyle,
                "concise",
                "~/.claude/output-styles/concise.md",
            ),
        ] {
            let request = new_item_request(item_type, lab.user(), name, "Does a thing");

            let check = lab.check_new_item(&request);

            let expected = format!("{shown} already exists");
            assert_eq!(problems(&check), [("name", expected.as_str())], "{name}");
            assert_eq!(
                lab.plan_new_item(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_new_claude_md_cannot_replace_the_one_in_its_place() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let before = lab.everything();

        for (target, file) in [
            (lab.user(), lab.profile_dir().join("CLAUDE.md")),
            (
                place(PlaceKind::Project, northwind.clone()),
                northwind.join("CLAUDE.md"),
            ),
            (
                place(PlaceKind::ProjectLocal, northwind.clone()),
                northwind.join("CLAUDE.local.md"),
            ),
        ] {
            let request = new_item_request(ItemType::ClaudeMd, target, "", "");

            let check = lab.check_new_item(&request);

            let expected = format!("{} already exists", lab.display(&file));
            assert_eq!(problems(&check), [("place", expected.as_str())], "{file:?}");
            assert_eq!(
                lab.plan_new_item(&request).unwrap_err().kind(),
                ErrorKind::Invalid
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_skill_named_like_the_synced_folder_is_refused_as_a_read_only_place() {
        let lab = lab();
        let before = lab.everything();
        let request = new_item_request(ItemType::Skill, lab.user(), "synced", "Does a thing");

        let check = lab.check_new_item(&request);

        let fields: Vec<&str> = check
            .errors
            .iter()
            .map(|error| error.field.as_str())
            .collect();
        assert_eq!(fields, ["place"]);
        assert_eq!(
            lab.plan_new_item(&request).unwrap_err().kind(),
            ErrorKind::Invalid
        );
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn project_only_you_takes_only_a_claude_md() {
        let lab = lab_in(Project::Northwind);
        let local = place(PlaceKind::ProjectLocal, lab.world.northwind());

        for item_type in [
            ItemType::Skill,
            ItemType::Agent,
            ItemType::Rule,
            ItemType::OutputStyle,
        ] {
            let request = new_item_request(item_type, local.clone(), "demo", "Does a thing");

            let check = lab.check_new_item(&request);

            assert_eq!(
                check,
                OperationCheck {
                    target: None,
                    errors: vec![FieldError::new(
                        "place",
                        "Only a CLAUDE.md file goes in Project (Only You)"
                    )],
                    warning: None,
                },
                "{item_type:?}"
            );
            assert_eq!(
                lab.plan_new_item(&request).unwrap_err().kind(),
                ErrorKind::Invalid
            );
        }
    }

    #[test]
    fn a_place_rust_did_not_list_is_refused() {
        let lab = lab();
        let stranger = lab.world.root().join("elsewhere");
        let before = lab.everything();

        for kind in [PlaceKind::User, PlaceKind::Project, PlaceKind::ProjectLocal] {
            let request = new_item_request(
                ItemType::Skill,
                place(kind, stranger.clone()),
                "demo",
                "Does a thing",
            );

            let check = lab.check_new_item(&request);

            let fields: Vec<&str> = check
                .errors
                .iter()
                .map(|error| error.field.as_str())
                .collect();
            assert_eq!(fields, ["place"], "{kind:?}");
            assert_eq!(
                lab.plan_new_item(&request).unwrap_err().kind(),
                ErrorKind::Invalid
            );
        }
        assert!(!stranger.exists());
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_place_that_does_not_take_a_type_says_it_has_no_place_for_its_plural_noun() {
        let lab = lab_in(Project::Northwind);
        let profile = lab.profile_dir();

        lab.with(|context| {
            let user = context
                .places
                .resolve(
                    context.detail.paths,
                    &place(PlaceKind::User, profile.clone()),
                )
                .unwrap();
            for (item_type, noun) in [
                (ItemType::Hook, "hooks"),
                (ItemType::McpServer, "MCP servers"),
                (ItemType::Settings, "settings files"),
                (ItemType::MemoryNote, "memory notes"),
            ] {
                assert_eq!(
                    super::places::not_taken(item_type, &user),
                    FieldError::new("place", format!("{} has no place for {noun}", user.label)),
                    "{item_type:?}"
                );
            }
        });
    }

    #[test]
    fn new_item_refuses_types_it_does_not_make_by_their_plural_noun() {
        let lab = lab();

        for (item_type, noun) in [
            (ItemType::Command, "commands"),
            (ItemType::Hook, "hooks"),
            (ItemType::McpServer, "MCP servers"),
            (ItemType::Settings, "settings files"),
            (ItemType::MemoryNote, "memory notes"),
        ] {
            let request = new_item_request(item_type, lab.user(), "demo", "Does a thing");

            let planned = lab.plan_new_item(&request);

            assert!(
                matches!(
                    &planned,
                    Err(AppError::Invalid(message)) if *message == format!("New Item doesn't make {noun}")
                ),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn new_item_makes_only_skills_agents_rules_output_styles_and_claude_md_files() {
        let lab = lab();

        for item_type in [
            ItemType::Command,
            ItemType::Hook,
            ItemType::McpServer,
            ItemType::Settings,
            ItemType::MemoryNote,
        ] {
            let request = new_item_request(item_type, lab.user(), "demo", "Does a thing");

            let checked = lab.with(|context| new_item::check(context, &request));
            let planned = lab.plan_new_item(&request);

            assert_eq!(
                checked.unwrap_err().kind(),
                ErrorKind::Invalid,
                "{item_type:?}"
            );
            assert_eq!(
                planned.unwrap_err().kind(),
                ErrorKind::Invalid,
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn the_same_name_elsewhere_only_warns() {
        let lab = lab();

        let warned = new_item_request(ItemType::Skill, lab.work(), "release-notes", "Does a thing");
        let unique = new_item_request(
            ItemType::Skill,
            lab.work(),
            "ticket-summary",
            "Does a thing",
        );
        let rule = new_item_request(ItemType::Rule, lab.work(), "typescript", "");

        assert_eq!(
            lab.check_new_item(&warned).warning.as_deref(),
            Some(
                "A skill named release-notes is in User already; Claude Code uses only one of them"
            )
        );
        assert_eq!(
            lab.check_new_item(&rule).warning.as_deref(),
            Some("A rule named typescript is in User already; Claude Code uses only one of them")
        );
        assert_eq!(lab.check_new_item(&unique).warning, None);
        assert!(lab.check_new_item(&warned).errors.is_empty());
        lab.apply(lab.plan_new_item(&warned));
        assert!(
            lab.work_dir()
                .join("skills/release-notes/SKILL.md")
                .is_file()
        );
    }

    #[test]
    fn a_name_taken_in_the_same_place_is_an_error_not_a_warning() {
        let lab = lab();
        let request =
            new_item_request(ItemType::Skill, lab.user(), "release-notes", "Does a thing");

        let check = lab.check_new_item(&request);

        assert_eq!(check.warning, None);
        assert_eq!(check.errors.len(), 1);
    }

    #[test]
    fn the_new_item_sheet_starts_on_a_skill_in_the_open_profile() {
        let lab = lab();

        let form = lab
            .with(|context| new_item::form(context, &NewItemHint::default()))
            .unwrap();

        assert_eq!(form.item_type, ItemType::Skill);
        assert_eq!(form.place, lab.user());
        let types: Vec<(ItemType, &str)> = form
            .types
            .iter()
            .map(|choice| (choice.item_type, choice.label.as_str()))
            .collect();
        assert_eq!(
            types,
            [
                (ItemType::Skill, "Skill"),
                (ItemType::Agent, "Agent"),
                (ItemType::Rule, "Rule"),
                (ItemType::OutputStyle, "Output style"),
                (ItemType::ClaudeMd, "Context file"),
            ]
        );
        let mut fields: Vec<&str> = form
            .check
            .errors
            .iter()
            .map(|error| error.field.as_str())
            .collect();
        fields.dedup();
        assert_eq!(fields, ["name", "description"]);
        assert_eq!(form.check.target, None);
        assert!(form.places.iter().any(|info| info.place == lab.work()));
    }

    #[test]
    fn the_sheet_is_preselected_from_the_selected_row_and_the_sidebar_group() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let shared = place(PlaceKind::Project, northwind.clone());
        let local = place(PlaceKind::ProjectLocal, northwind.clone());
        let row = |id: String| NewItemHint {
            row: Some(id),
            group: None,
        };
        let group = |key: &str| NewItemHint {
            row: None,
            group: Some(key.into()),
        };
        let cases = vec![
            (
                row(lab.id_of(Source::User, ItemType::Skill, "release-notes")),
                ItemType::Skill,
                lab.user(),
            ),
            (
                row(lab.id_of(Source::Project, ItemType::Skill, "publish")),
                ItemType::Skill,
                shared.clone(),
            ),
            (
                row(lab.id_of(Source::Project, ItemType::Rule, "markdown-notes.md")),
                ItemType::Rule,
                shared.clone(),
            ),
            (
                row(file_id(&northwind.join(".claude/rules/markdown-notes.md"))),
                ItemType::Rule,
                shared.clone(),
            ),
            (
                row(lab.id_where(|item| {
                    item.source == Source::ProjectLocal && item.item_type == ItemType::ClaudeMd
                })),
                ItemType::ClaudeMd,
                local,
            ),
            (
                row(lab.id_of(Source::User, ItemType::Command, "standup")),
                ItemType::Skill,
                lab.user(),
            ),
            (
                row(lab.id_where(|item| {
                    matches!(item.source, Source::Plugin { .. })
                        && item.item_type == ItemType::Skill
                })),
                ItemType::Skill,
                lab.user(),
            ),
            (row("nothing".into()), ItemType::Skill, lab.user()),
            (group("agent"), ItemType::Agent, lab.user()),
            (group("output-style"), ItemType::OutputStyle, lab.user()),
            (group("settings"), ItemType::Skill, lab.user()),
            (group("user"), ItemType::Skill, lab.user()),
            (group("project"), ItemType::Skill, shared.clone()),
            (group("project-local"), ItemType::Skill, shared.clone()),
            (
                NewItemHint {
                    row: Some(lab.id_of(Source::User, ItemType::Skill, "release-notes")),
                    group: Some("agent".into()),
                },
                ItemType::Skill,
                lab.user(),
            ),
            (NewItemHint::default(), ItemType::Skill, lab.user()),
        ];

        for (hint, item_type, expected_place) in cases {
            let form = lab.with(|context| new_item::form(context, &hint)).unwrap();

            assert_eq!(
                (form.item_type, form.place),
                (item_type, expected_place),
                "{hint:?}"
            );
        }
    }

    // New File

    #[test]
    fn a_file_is_added_next_to_the_row_in_a_folder_the_owner_keeps() {
        let lab = lab_in(Project::Northwind);
        let profile = lab.profile_dir();
        let northwind = lab.world.northwind();
        let memory = lab.world.default_profile().memory_dir(&northwind);
        let skill = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        for (row, folder) in [
            (folder_row(&profile), profile.clone()),
            (folder_row(&profile.join("rules")), profile.join("rules")),
            (
                file_id(&profile.join("rules/typescript.md")),
                profile.join("rules"),
            ),
            (skill, profile.join("skills/release-notes")),
            (
                folder_row(&northwind.join(".claude")),
                northwind.join(".claude"),
            ),
            (
                folder_row(&northwind.join(".claude/rules")),
                northwind.join(".claude/rules"),
            ),
            (folder_row(&memory), memory.clone()),
        ] {
            let form = lab.with(|context| new_file::form(context, &row)).unwrap();

            assert_eq!(form.folder, folder, "{row}");
            assert_eq!(form.display_folder, lab.display(&folder), "{row}");
            assert_eq!(form.row, row);
            assert_eq!(
                form.check,
                OperationCheck {
                    target: None,
                    errors: vec![FieldError::new("name", "Name is required")],
                    warning: None,
                },
                "{row}"
            );
        }
    }

    #[test]
    fn a_new_file_is_empty_and_shows_in_the_open_environment() {
        let lab = lab_in(Project::Northwind);
        let rules = lab.profile_dir().join("rules");
        let row = folder_row(&rules);

        let check = lab.check_new_file(&row, "notes.txt");
        let landing = lab.apply(lab.plan_new_file(&row, "notes.txt"));

        assert_eq!(
            check,
            OperationCheck {
                target: Some("~/.claude/rules/notes.txt".into()),
                errors: Vec::new(),
                warning: None,
            }
        );
        assert_eq!(fs::read(rules.join("notes.txt")).unwrap(), Vec::<u8>::new());
        assert_eq!(
            landing,
            Landing {
                path: rules.join("notes.txt"),
                profile: lab.profile_dir(),
                project: Some(lab.world.northwind()),
                label: "~/.claude/rules".into(),
                in_current: true,
                message: "New file notes.txt".into(),
            }
        );
    }

    #[test]
    fn the_review_of_a_new_file_is_one_empty_new_file() {
        let lab = lab();
        let row = folder_row(&lab.profile_dir().join("rules"));

        let (plan, _) = lab.plan_new_file(&row, "notes.txt").unwrap();

        let view = plan.view("plan-1".into());
        assert_eq!(view.summary, "New file notes.txt");
        assert!(view.changed);
        assert_eq!(view.files.len(), 1);
        assert_eq!(view.files[0].display_path, "~/.claude/rules/notes.txt");
        assert_eq!(view.files[0].note.as_deref(), Some("New file"));
    }

    #[test]
    fn a_file_can_be_added_inside_a_skill_folder_and_in_a_project_dot_claude_folder() {
        let lab = lab_in(Project::Northwind);
        let skill = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let dot_claude = lab.world.northwind().join(".claude");

        lab.apply(lab.plan_new_file(&skill, "checklist.md"));
        lab.apply(lab.plan_new_file(&folder_row(&dot_claude), "notes.md"));

        assert!(
            lab.profile_dir()
                .join("skills/release-notes/checklist.md")
                .is_file()
        );
        assert!(dot_claude.join("notes.md").is_file());
    }

    #[test]
    fn a_file_name_is_checked_before_anything_is_planned() {
        let lab = lab();
        let row = folder_row(&lab.profile_dir().join("rules"));
        let before = lab.everything();

        for (name, message) in [
            ("", "Name is required"),
            ("sub/notes.txt", "A name without / or :"),
            ("a:b", "A name without / or :"),
            (".env", "A name that doesn't start with a dot"),
            (" notes.txt", "No line breaks or spaces around the name"),
        ] {
            let check = lab.check_new_file(&row, name);

            assert_eq!(
                check,
                OperationCheck {
                    target: None,
                    errors: vec![FieldError::new("name", message)],
                    warning: None,
                },
                "{name:?}"
            );
            assert_eq!(
                lab.plan_new_file(&row, name).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name:?}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn an_existing_file_or_link_blocks_a_new_file_of_the_same_name() {
        let lab = lab();
        let rules = lab.profile_dir().join("rules");
        symlink(
            lab.world.root().join("nowhere.md"),
            rules.join("dangling.md"),
        )
        .unwrap();
        let row = folder_row(&rules);
        let before = lab.everything();

        for name in ["typescript.md", "dangling.md"] {
            let check = lab.check_new_file(&row, name);

            let expected = format!("~/.claude/rules/{name} already exists");
            assert_eq!(
                check.target.as_deref(),
                Some(format!("~/.claude/rules/{name}").as_str())
            );
            assert_eq!(problems(&check), [("name", expected.as_str())], "{name}");
            assert_eq!(
                lab.plan_new_file(&row, name).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_file_that_appears_after_planning_is_never_replaced() {
        let lab = lab();
        let rules = lab.profile_dir().join("rules");
        let (plan, _) = lab.plan_new_file(&folder_row(&rules), "notes.txt").unwrap();
        fs::write(rules.join("notes.txt"), "mine\n").unwrap();

        let result = plan.apply(&lab.writer);

        assert!(result.is_err());
        assert_eq!(read(&rules.join("notes.txt")), "mine\n");
    }

    #[test]
    fn folders_the_owner_does_not_keep_refuse_a_new_file() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let before = lab.everything();
        let refused = [
            (folder_row(&northwind), ErrorKind::ReadOnly),
            (file_id(&northwind.join("CLAUDE.md")), ErrorKind::ReadOnly),
            (folder_row(&northwind.join("docs")), ErrorKind::ReadOnly),
            (
                folder_row(&lab.world.plugin_dir().join("skills")),
                ErrorKind::ReadOnly,
            ),
            (
                folder_row(lab.world.paths().managed().dir()),
                ErrorKind::ReadOnly,
            ),
            (
                folder_row(&lab.profile_dir().join("not-listed")),
                ErrorKind::ReadOnly,
            ),
            ("nothing".to_string(), ErrorKind::Invalid),
            ("import:row:/x.md".to_string(), ErrorKind::Invalid),
        ];

        for (row, kind) in refused {
            let request = NewFileRequest {
                row: row.clone(),
                name: "notes.txt".into(),
            };
            let results: [(&str, AppResult<()>); 3] = [
                ("form", lab.with(|c| new_file::form(c, &row)).map(drop)),
                (
                    "check",
                    lab.with(|c| new_file::check(c, &request)).map(drop),
                ),
                ("plan", lab.with(|c| new_file::plan(c, &request)).map(drop)),
            ];

            for (what, result) in results {
                assert_eq!(result.unwrap_err().kind(), kind, "{what} {row}");
            }
        }
        assert_eq!(lab.everything(), before);
    }

    // Duplicate

    #[test]
    fn the_duplicate_sheet_starts_in_the_items_place_with_the_first_free_copy_name() {
        let lab = lab_in(Project::Northwind);
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let form = lab.transfer_form(Operation::Duplicate, &id).unwrap();

        assert_eq!(form.operation, Operation::Duplicate);
        assert_eq!(form.title, "Duplicate Release notes");
        assert_eq!(form.action, "Duplicate");
        assert_eq!(form.name, "release-notes-copy");
        assert!(form.name_editable);
        assert_eq!(form.place, Some(lab.user()));
        assert_eq!(
            form.check,
            OperationCheck {
                target: Some("~/.claude/skills/release-notes-copy/SKILL.md".into()),
                errors: Vec::new(),
                warning: None,
            }
        );
        let kinds: Vec<PlaceKind> = form.places.iter().map(|info| info.place.kind).collect();
        assert!(!kinds.contains(&PlaceKind::ProjectLocal));
        assert_eq!(
            kinds
                .iter()
                .filter(|kind| **kind == PlaceKind::Project)
                .count(),
            2
        );
    }

    #[test]
    fn duplicating_a_skill_copies_every_file_and_changes_only_the_declared_name() {
        let lab = lab();
        let skill = lab.profile_dir().join("skills/release-notes");
        write(&skill.join(".hidden"), "keep me\n");
        write(&skill.join(".DS_Store"), "finder");
        write(&skill.join("scripts/deep/extra.txt"), "extra\n");
        let original = read(&skill.join("SKILL.md"));
        let before = lab.everything();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let (name, landing) = lab.duplicate(&id);

        assert_eq!(name, "release-notes-copy");
        let mut expected = with_copy(
            &before,
            "home/.claude/skills/release-notes",
            "home/.claude/skills/release-notes-copy",
            &[".DS_Store"],
        );
        expected.insert(
            PathBuf::from("home/.claude/skills/release-notes-copy/SKILL.md"),
            Some(
                original
                    .replacen("name: release-notes\n", "name: release-notes-copy\n", 1)
                    .into_bytes(),
            ),
        );
        assert_eq!(lab.everything(), expected);
        let copy = lab.profile_dir().join("skills/release-notes-copy");
        assert_eq!(mode(&copy.join("scripts/collect.sh")), 0o755);
        assert_eq!(mode(&skill.join("scripts/collect.sh")), 0o755);
        assert_eq!(
            landing,
            Landing {
                path: copy.join("SKILL.md"),
                profile: lab.profile_dir(),
                project: None,
                label: lab.label_of(&lab.user()),
                in_current: true,
                message: "Duplicate Release notes as release-notes-copy".into(),
            }
        );
    }

    #[test]
    fn copies_of_the_same_item_count_up() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let skills = lab.profile_dir().join("skills");

        let names: Vec<String> = (0..3).map(|_| lab.duplicate(&id).0).collect();

        assert_eq!(
            names,
            [
                "release-notes-copy",
                "release-notes-copy-2",
                "release-notes-copy-3"
            ]
        );
        for name in &names {
            assert!(skills.join(name).join("SKILL.md").is_file(), "{name}");
        }
    }

    #[test]
    fn duplicating_a_rule_or_agent_keeps_its_subfolder_and_text() {
        let lab = lab();
        let profile = lab.profile_dir();
        write(
            &profile.join("rules/frontend/react.md"),
            "# React\n\n- Hooks only.\n",
        );
        let before = lab.everything();
        let react = lab.id_at(&profile.join("rules/frontend/react.md"));
        let typescript = lab.id_of(Source::User, ItemType::Rule, "typescript.md");
        let reviewer = lab.id_of(Source::User, ItemType::Agent, "code-reviewer");

        let names = [&react, &typescript, &reviewer].map(|id| lab.duplicate(id).0);

        assert_eq!(
            names,
            ["react-copy", "typescript-copy", "code-reviewer-copy"]
        );
        let mut expected = before;
        for (to, text) in [
            (
                "home/.claude/rules/frontend/react-copy.md",
                read(&profile.join("rules/frontend/react.md")),
            ),
            (
                "home/.claude/rules/typescript-copy.md",
                read(&profile.join("rules/typescript.md")),
            ),
            (
                "home/.claude/agents/code-reviewer-copy.md",
                read(&profile.join("agents/code-reviewer.md")).replacen(
                    "name: code-reviewer\n",
                    "name: code-reviewer-copy\n",
                    1,
                ),
            ),
        ] {
            expected.insert(PathBuf::from(to), Some(text.into_bytes()));
        }
        assert_eq!(lab.everything(), expected);
    }

    #[test]
    fn duplicating_into_another_place_keeps_the_name_and_warns_about_the_twin() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Rule, "typescript.md");
        let request = transfer_request(Operation::Duplicate, &id, Some(lab.work()), "typescript");

        let check = lab.check_transfer(&request);
        let landing = lab.apply(lab.plan_transfer(&request));

        assert_eq!(
            check.target.as_deref(),
            Some("~/.claude-work/rules/typescript.md")
        );
        assert!(check.errors.is_empty());
        assert_eq!(
            check.warning.as_deref(),
            Some("A rule named typescript is in User already; Claude Code uses only one of them")
        );
        assert_eq!(
            read(&lab.work_dir().join("rules/typescript.md")),
            read(&lab.profile_dir().join("rules/typescript.md"))
        );
        assert!(!landing.in_current);
        assert_eq!(landing.profile, lab.work_dir());
    }

    #[test]
    fn a_name_taken_in_the_target_blocks_a_duplicate_and_nothing_is_replaced() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let before = lab.everything();

        for (place, name, shown) in [
            (
                lab.user(),
                "meeting-summary",
                "~/.claude/skills/meeting-summary",
            ),
            (
                lab.user(),
                "release-notes",
                "~/.claude/skills/release-notes",
            ),
            (
                lab.work(),
                "ticket-triage",
                "~/.claude-work/skills/ticket-triage",
            ),
        ] {
            let request = transfer_request(Operation::Duplicate, &id, Some(place), name);

            let check = lab.check_transfer(&request);

            let expected = format!("{shown} already exists");
            assert_eq!(problems(&check), [("name", expected.as_str())], "{name}");
            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_duplicate_needs_a_valid_name_and_a_listed_place() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let stranger = lab.world.root().join("elsewhere");
        let before = lab.everything();

        for (place, name, field) in [
            (Some(lab.user()), "Release Notes 2", "name"),
            (Some(lab.user()), "", "name"),
            (
                Some(place(PlaceKind::User, stranger.clone())),
                "fine-name",
                "place",
            ),
            (None, "fine-name", "place"),
        ] {
            let request = transfer_request(Operation::Duplicate, &id, place, name);

            let check = lab.check_transfer(&request);

            let fields: Vec<&str> = check
                .errors
                .iter()
                .map(|error| error.field.as_str())
                .collect();
            assert_eq!(fields, [field], "{name:?}");
            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name:?}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_file_that_is_not_text_is_copied_byte_for_byte_and_the_review_says_so() {
        let lab = lab();
        let skill = lab.profile_dir().join("skills/release-notes");
        fs::write(skill.join("logo.bin"), [0xffu8, 0xfe, 0x00, 0x01]).unwrap();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let request = transfer_request(
            Operation::Duplicate,
            &id,
            Some(lab.user()),
            "release-notes-copy",
        );

        let (plan, _) = lab.plan_transfer(&request).unwrap();
        let view = plan.view("plan-1".into());
        plan.apply(&lab.writer).unwrap();

        let copy = lab.profile_dir().join("skills/release-notes-copy/logo.bin");
        assert_eq!(fs::read(copy).unwrap(), [0xffu8, 0xfe, 0x00, 0x01]);
        let notes: Vec<(&str, Option<&str>)> = view
            .files
            .iter()
            .map(|file| (file.display_path.as_str(), file.note.as_deref()))
            .collect();
        assert!(notes.contains(&(
            "~/.claude/skills/release-notes-copy/logo.bin",
            Some("Copied from ~/.claude/skills/release-notes/logo.bin · not text, 4 bytes")
        )));
        assert!(notes.contains(&(
            "~/.claude/skills/release-notes-copy/SKILL.md",
            Some("Copied from ~/.claude/skills/release-notes/SKILL.md")
        )));
    }

    #[test]
    fn a_read_only_item_can_be_duplicated_into_a_place_and_stays_where_it_is() {
        let lab = lab();
        let plugin_skill = lab.world.plugin_dir().join("skills/pr-checklist");
        let plugin_before = snapshot(&plugin_skill);
        let id = lab.id_where(|item| {
            matches!(item.source, Source::Plugin { .. }) && item.item_type == ItemType::Skill
        });

        let form = lab.transfer_form(Operation::Duplicate, &id).unwrap();
        let landing = lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Duplicate,
            &id,
            form.place.clone(),
            &form.name,
        )));

        assert_eq!(form.name, "pr-checklist");
        assert_eq!(form.place, Some(lab.user()));
        assert_eq!(
            form.check.warning.as_deref(),
            Some(
                "A skill named pr-checklist is in review-kit already; Claude Code uses only one of them"
            )
        );
        let copy = lab.profile_dir().join("skills/pr-checklist");
        assert_eq!(snapshot(&copy), plugin_before);
        assert_eq!(snapshot(&plugin_skill), plugin_before);
        assert_eq!(landing.path, copy.join("SKILL.md"));
    }

    #[test]
    fn a_claude_md_can_be_duplicated_into_another_projects_place_but_never_over_itself() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let id = lab.id_of(Source::User, ItemType::ClaudeMd, "CLAUDE.md");
        let original = read(&lab.profile_dir().join("CLAUDE.md"));

        let form = lab.transfer_form(Operation::Duplicate, &id).unwrap();

        assert!(!form.name_editable);
        assert_eq!(form.name, "CLAUDE.md");
        assert_eq!(
            problems(&form.check),
            [("place", "~/.claude/CLAUDE.md already exists")]
        );
        let into_project = transfer_request(
            Operation::Duplicate,
            &id,
            Some(place(PlaceKind::Project, project.clone())),
            "ignored",
        );
        let landing = lab.apply(lab.plan_transfer(&into_project));
        assert_eq!(read(&project.join("CLAUDE.md")), original);
        assert_eq!(read(&lab.profile_dir().join("CLAUDE.md")), original);
        assert!(landing.in_current);
    }

    #[test]
    fn a_skill_folder_is_copied_whole_up_to_five_hundred_files() {
        let lab = lab();
        let dir = lab.profile_dir().join("skills/big-skill");
        write(
            &dir.join("SKILL.md"),
            "---\nname: big-skill\ndescription: Many files\n---\n\nBody\n",
        );
        for number in 1..500 {
            fs::write(dir.join(format!("f{number}.txt")), "x").unwrap();
        }
        let id = lab.id_at(&dir.join("SKILL.md"));
        let request = transfer_request(
            Operation::Duplicate,
            &id,
            Some(lab.user()),
            "big-skill-copy",
        );

        lab.apply(lab.plan_transfer(&request));

        let copy = lab.profile_dir().join("skills/big-skill-copy");
        assert_eq!(fs::read_dir(&copy).unwrap().count(), 500);
    }

    #[test]
    fn a_skill_folder_of_more_than_five_hundred_files_is_refused() {
        let lab = lab();
        let dir = lab.profile_dir().join("skills/big-skill");
        write(
            &dir.join("SKILL.md"),
            "---\nname: big-skill\ndescription: Many files\n---\n\nBody\n",
        );
        for number in 1..501 {
            fs::write(dir.join(format!("f{number}.txt")), "x").unwrap();
        }
        let id = lab.id_at(&dir.join("SKILL.md"));
        let before = lab.everything();

        for (operation, place, name) in [
            (Operation::Duplicate, Some(lab.user()), "big-skill-copy"),
            (Operation::Move, Some(lab.work()), ""),
            (Operation::Rename, None, "bigger-skill"),
        ] {
            let request = transfer_request(operation, &id, place, name);

            let err = lab.plan_transfer(&request).unwrap_err();

            assert!(
                matches!(&err, AppError::Invalid(message) if *message == format!(
                    "{} holds too many or too large files to move here; use Finder",
                    dir.display()
                )),
                "{operation:?}: {err:?}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_skill_folder_over_fifty_megabytes_is_refused() {
        let lab = lab();
        let dir = lab.profile_dir().join("skills/heavy");
        write(
            &dir.join("SKILL.md"),
            "---\nname: heavy\ndescription: Big file\n---\n\nBody\n",
        );
        fs::write(dir.join("blob.bin"), vec![0u8; 50 * 1024 * 1024 + 1]).unwrap();
        let id = lab.id_at(&dir.join("SKILL.md"));
        let request = transfer_request(Operation::Duplicate, &id, Some(lab.user()), "heavy-copy");

        let err = lab.plan_transfer(&request).unwrap_err();

        assert!(
            matches!(&err, AppError::Invalid(message) if *message == format!(
                "{} holds too many or too large files to move here; use Finder",
                dir.display()
            )),
            "{err:?}"
        );
        assert!(!lab.profile_dir().join("skills/heavy-copy").exists());
    }

    #[test]
    fn a_linked_file_is_copied_as_a_file_but_a_move_or_rename_refuses_it() {
        let lab = lab();
        let skill = lab.profile_dir().join("skills/release-notes");
        let outside = lab.world.root().join("outside-notes.md");
        fs::write(&outside, "linked text\n").unwrap();
        let link = skill.join("linked.md");
        symlink(&outside, &link).unwrap();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let before = lab.everything();

        for (operation, place, name) in [
            (Operation::Move, Some(lab.work()), ""),
            (Operation::Rename, None, "release-brief"),
        ] {
            let request = transfer_request(operation, &id, place, name);

            let err = lab.plan_transfer(&request).unwrap_err();

            assert!(
                matches!(&err, AppError::Invalid(message) if *message == format!(
                    "{} is a symbolic link; move it in Finder",
                    link.display()
                )),
                "{operation:?}: {err:?}"
            );
            assert_eq!(
                lab.transfer_form(operation, &id).unwrap_err().kind(),
                ErrorKind::Invalid
            );
        }
        assert_eq!(lab.everything(), before);
        lab.duplicate(&id);
        let copy = lab
            .profile_dir()
            .join("skills/release-notes-copy/linked.md");
        assert!(fs::symlink_metadata(&copy).unwrap().is_file());
        assert_eq!(read(&copy), "linked text\n");
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    }

    #[test]
    fn a_linked_folder_inside_a_skill_is_refused_by_every_operation() {
        let lab = lab();
        let skill = lab.profile_dir().join("skills/release-notes");
        let outside = lab.world.root().join("outside-dir");
        write(&outside.join("a.md"), "outside\n");
        symlink(&outside, skill.join("refs")).unwrap();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let before = lab.everything();

        for (operation, place, name) in [
            (Operation::Duplicate, Some(lab.user()), "release-notes-copy"),
            (Operation::Move, Some(lab.work()), ""),
            (Operation::Rename, None, "release-brief"),
        ] {
            let request = transfer_request(operation, &id, place, name);

            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{operation:?}"
            );
            assert_eq!(
                lab.transfer_form(operation, &id).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{operation:?}"
            );
        }
        assert_eq!(lab.everything(), before);
        assert_eq!(read(&outside.join("a.md")), "outside\n");
    }

    // Move

    #[test]
    fn the_move_sheet_keeps_the_name_and_proposes_another_place() {
        let lab = lab_in(Project::Northwind);
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let form = lab.transfer_form(Operation::Move, &id).unwrap();

        assert_eq!(form.title, "Move Release notes");
        assert_eq!(form.action, "Move");
        assert_eq!(form.name, "release-notes");
        assert!(!form.name_editable);
        assert_eq!(form.place, Some(lab.work()));
        assert_eq!(
            form.check,
            OperationCheck {
                target: Some("~/.claude-work/skills/release-notes/SKILL.md".into()),
                errors: Vec::new(),
                warning: None,
            }
        );
    }

    #[test]
    fn moving_a_skill_to_another_profile_moves_every_file_and_leaves_no_empty_folder() {
        let lab = lab_in(Project::Northwind);
        let skill = lab.profile_dir().join("skills/release-notes");
        write(&skill.join(".hidden"), "keep me\n");
        write(&skill.join(".DS_Store"), "finder");
        write(&skill.join("scripts/.DS_Store"), "finder");
        let before = lab.everything();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let landing = lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "ignored",
        )));

        let expected = with_move(
            &before,
            "home/.claude/skills/release-notes",
            "home/.claude-work/skills/release-notes",
            &[".DS_Store", "scripts/.DS_Store"],
        );
        assert_eq!(lab.everything(), expected);
        let moved = lab.work_dir().join("skills/release-notes");
        assert_eq!(mode(&moved.join("scripts/collect.sh")), 0o755);
        assert_eq!(
            landing,
            Landing {
                path: moved.join("SKILL.md"),
                profile: lab.work_dir(),
                project: Some(lab.world.northwind()),
                label: lab.label_of(&lab.work()),
                in_current: false,
                message: format!("Move Release notes to {}", lab.label_of(&lab.work())),
            }
        );
    }

    #[test]
    fn the_review_of_a_move_lists_the_new_files_and_says_where_each_came_from() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let (plan, _) = lab
            .plan_transfer(&transfer_request(
                Operation::Move,
                &id,
                Some(lab.work()),
                "",
            ))
            .unwrap();

        let view = plan.view("plan-1".into());
        assert_eq!(
            view.summary,
            format!("Move Release notes to {}", lab.label_of(&lab.work()))
        );
        assert!(view.changed);
        let shown: Vec<(&str, Option<&str>)> = view
            .files
            .iter()
            .map(|file| (file.display_path.as_str(), file.note.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                (
                    "~/.claude-work/skills/release-notes/SKILL.md",
                    Some("Moved from ~/.claude/skills/release-notes/SKILL.md")
                ),
                (
                    "~/.claude-work/skills/release-notes/scripts/collect.sh",
                    Some("Moved from ~/.claude/skills/release-notes/scripts/collect.sh")
                ),
                (
                    "~/.claude-work/skills/release-notes/template.md",
                    Some("Moved from ~/.claude/skills/release-notes/template.md")
                ),
            ]
        );
    }

    #[test]
    fn moving_a_skill_into_a_project_puts_it_in_the_projects_skills_folder() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let shared = place(PlaceKind::Project, northwind.clone());

        let landing =
            lab.apply(lab.plan_transfer(&transfer_request(Operation::Move, &id, Some(shared), "")));

        let moved = northwind.join(".claude/skills/release-notes");
        assert!(moved.join("SKILL.md").is_file() && moved.join("template.md").is_file());
        assert!(!lab.profile_dir().join("skills/release-notes").exists());
        assert!(
            lab.profile_dir()
                .join("skills/meeting-summary/SKILL.md")
                .is_file()
        );
        assert!(landing.in_current);
        assert_eq!(landing.path, moved.join("SKILL.md"));
    }

    #[test]
    fn moving_a_skill_keeps_its_text_byte_for_byte() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let original = read(&lab.profile_dir().join("skills/release-notes/SKILL.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "",
        )));

        assert_eq!(
            read(&lab.work_dir().join("skills/release-notes/SKILL.md")),
            original
        );
    }

    #[test]
    fn moving_a_nested_rule_keeps_its_subfolder_and_prunes_the_folders_it_emptied() {
        let lab = lab();
        let profile = lab.profile_dir();
        write(&profile.join("rules/a/b/deep.md"), "# Deep\n\n- Be deep.\n");
        let before = lab.everything();
        let id = lab.id_at(&profile.join("rules/a/b/deep.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "",
        )));

        let expected = with_folders(
            with_move(
                &before,
                "home/.claude/rules/a",
                "home/.claude-work/rules/a",
                &[],
            ),
            &["home/.claude-work/rules"],
        );
        assert_eq!(lab.everything(), expected);
        assert!(profile.join("rules/typescript.md").is_file());
        assert_eq!(
            read(&lab.work_dir().join("rules/a/b/deep.md")),
            "# Deep\n\n- Be deep.\n"
        );
    }

    #[test]
    fn a_folder_that_still_holds_something_else_is_left_where_it_is() {
        let lab = lab();
        let profile = lab.profile_dir();
        write(&profile.join("rules/a/b/deep.md"), "# Deep\n");
        write(&profile.join("rules/a/notes.txt"), "mine\n");
        let id = lab.id_at(&profile.join("rules/a/b/deep.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "",
        )));

        assert!(!profile.join("rules/a/b").exists());
        assert_eq!(read(&profile.join("rules/a/notes.txt")), "mine\n");
        assert!(lab.work_dir().join("rules/a/b/deep.md").is_file());
    }

    #[test]
    fn the_type_folder_is_never_pruned_even_when_a_move_empties_it() {
        let lab = lab_in(Project::Northwind);
        let northwind = lab.world.northwind();
        let acme = lab.world.acme();
        let id = lab.id_of(Source::Project, ItemType::Rule, "markdown-notes.md");
        let original = read(&northwind.join(".claude/rules/markdown-notes.md"));
        let item_name = lab.name_of(&id);

        let landing = lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(place(PlaceKind::Project, acme.clone())),
            "",
        )));

        assert!(is_empty_dir(&northwind.join(".claude/rules")));
        assert!(northwind.join(".claude/settings.json").is_file());
        assert_eq!(
            read(&acme.join(".claude/rules/markdown-notes.md")),
            original
        );
        assert_eq!(
            landing,
            Landing {
                path: acme.join(".claude/rules/markdown-notes.md"),
                profile: lab.profile_dir(),
                project: Some(acme.clone()),
                message: format!(
                    "Move {} to {}",
                    item_name,
                    lab.label_of(&place(PlaceKind::Project, acme.clone()))
                ),
                label: lab.label_of(&place(PlaceKind::Project, acme)),
                in_current: false,
            }
        );
    }

    #[test]
    fn moving_a_command_keeps_its_file_name_and_leaves_the_commands_folder() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Command, "standup");
        let original = read(&lab.profile_dir().join("commands/standup.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "",
        )));

        assert_eq!(read(&lab.work_dir().join("commands/standup.md")), original);
        assert!(is_empty_dir(&lab.profile_dir().join("commands")));
    }

    #[test]
    fn moving_a_claude_md_removes_the_original_and_leaves_the_profile_folder() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let id = lab.id_of(Source::User, ItemType::ClaudeMd, "CLAUDE.md");
        let original = read(&lab.profile_dir().join("CLAUDE.md"));
        let request = transfer_request(
            Operation::Move,
            &id,
            Some(place(PlaceKind::Project, project.clone())),
            "",
        );

        let form = lab.transfer_form(Operation::Move, &id).unwrap();
        let landing = lab.apply(lab.plan_transfer(&request));

        assert!(!form.name_editable);
        assert_eq!(read(&project.join("CLAUDE.md")), original);
        assert!(!lab.profile_dir().join("CLAUDE.md").exists());
        assert!(lab.profile_dir().join("settings.json").is_file());
        assert_eq!(landing.path, project.join("CLAUDE.md"));
        assert!(landing.in_current);
    }

    #[test]
    fn a_move_never_replaces_what_is_in_the_target() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let md = lab.id_of(Source::User, ItemType::ClaudeMd, "CLAUDE.md");
        write(
            &lab.work_dir().join("skills/release-notes/SKILL.md"),
            "mine\n",
        );
        let before = lab.everything();

        for (id, place, shown) in [
            (id, lab.work(), "~/.claude-work/skills/release-notes"),
            (md, lab.work(), "~/.claude-work/CLAUDE.md"),
        ] {
            let request = transfer_request(Operation::Move, &id, Some(place), "");

            let check = lab.check_transfer(&request);

            let expected = format!("{shown} already exists");
            assert_eq!(problems(&check), [("place", expected.as_str())], "{shown}");
            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{shown}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_move_to_the_items_own_place_is_refused() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let request = transfer_request(Operation::Move, &id, Some(lab.user()), "");

        let check = lab.check_transfer(&request);

        assert_eq!(
            check,
            OperationCheck {
                target: None,
                errors: vec![FieldError::new("place", "It is there already")],
                warning: None,
            }
        );
        assert_eq!(
            lab.plan_transfer(&request).unwrap_err().kind(),
            ErrorKind::Invalid
        );
    }

    #[test]
    fn a_move_asks_for_a_listed_place_that_takes_the_type() {
        let lab = lab_in(Project::Northwind);
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let local = place(PlaceKind::ProjectLocal, lab.world.northwind());
        let stranger = place(PlaceKind::User, lab.world.root().join("elsewhere"));

        let to_local = lab.check_transfer(&transfer_request(Operation::Move, &id, Some(local), ""));
        let to_stranger =
            lab.check_transfer(&transfer_request(Operation::Move, &id, Some(stranger), ""));
        let to_nowhere = lab.check_transfer(&transfer_request(Operation::Move, &id, None, ""));

        assert_eq!(
            problems(&to_local),
            [("place", "Only a CLAUDE.md file goes in Project (Only You)")]
        );
        assert_eq!(to_stranger.errors.len(), 1);
        assert_eq!(to_stranger.errors[0].field, "place");
        assert_eq!(problems(&to_nowhere), [("place", "Choose where it goes")]);
    }

    #[test]
    fn a_plan_that_went_stale_is_refused_before_anything_is_written() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let (plan, _) = lab
            .plan_transfer(&transfer_request(
                Operation::Move,
                &id,
                Some(lab.work()),
                "",
            ))
            .unwrap();
        write(
            &lab.profile_dir().join("skills/release-notes/template.md"),
            "edited elsewhere\n",
        );
        let before = lab.everything();

        let result = plan.apply(&lab.writer);

        assert_eq!(result.unwrap_err().kind(), ErrorKind::Conflict);
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_target_that_appears_after_planning_stops_the_plan_before_the_first_write() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let (plan, _) = lab
            .plan_transfer(&transfer_request(
                Operation::Move,
                &id,
                Some(lab.work()),
                "",
            ))
            .unwrap();
        write(
            &lab.work_dir().join("skills/release-notes/template.md"),
            "mine\n",
        );
        let before = lab.everything();

        let result = plan.apply(&lab.writer);

        assert!(result.is_err());
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_declared_name_that_is_a_path_cannot_make_a_move_leave_the_target_place() {
        let lab = lab();
        let outside = lab.world.root().join("outside-item");
        let profile = lab.profile_dir();
        let work = lab.work_dir();

        for (index, declared) in [outside.display().to_string(), "../escape".to_string()]
            .iter()
            .enumerate()
        {
            let front = format!("---\nname: {declared}\ndescription: Odd\n---\n\nBody\n");
            let skill = profile.join(format!("skills/odd-{index}/SKILL.md"));
            let agent = profile.join(format!("agents/odd-{index}.md"));
            write(&skill, &front);
            write(&agent, &front);
            for (file, landing) in [
                (&skill, work.join(format!("skills/odd-{index}"))),
                (&agent, work.join(format!("agents/odd-{index}.md"))),
            ] {
                let id = lab.id_at(file);
                let request = transfer_request(Operation::Move, &id, Some(lab.work()), "");

                let (plan, _) = lab.plan_transfer(&request).unwrap();

                for planned in &plan.files {
                    match &planned.change {
                        FileChange::Copy { to, .. } => {
                            assert!(to.starts_with(&landing), "{declared}: {}", to.display())
                        }
                        FileChange::Delete { path, .. } | FileChange::RemoveDir { path } => {
                            assert!(path.starts_with(&profile), "{declared}: {}", path.display())
                        }
                        other => panic!("{declared}: {other:?}"),
                    }
                }
            }
        }
        assert!(!outside.exists());
        assert!(!lab.world.root().join("home/escape").exists());
    }

    #[test]
    fn a_skill_declaring_another_name_moves_under_its_folder_name_with_its_text_unchanged() {
        let lab = lab();
        let profile = lab.profile_dir();
        let text = "---\nname: bar\ndescription: Declares another name\n---\n\nBody\n";
        write(&profile.join("skills/foo/SKILL.md"), text);
        let id = lab.id_at(&profile.join("skills/foo/SKILL.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Move,
            &id,
            Some(lab.work()),
            "",
        )));

        assert_eq!(read(&lab.work_dir().join("skills/foo/SKILL.md")), text);
        assert!(!profile.join("skills/foo").exists());
        assert!(!lab.work_dir().join("skills/bar").exists());
    }

    #[test]
    fn a_target_whose_type_folder_links_outside_the_place_is_refused() {
        let lab = lab();
        let elsewhere = lab.world.root().join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::create_dir_all(lab.work_dir().join("rules")).unwrap();
        symlink(&elsewhere, lab.work_dir().join("rules/frontend")).unwrap();
        write(
            &lab.profile_dir().join("rules/frontend/react.md"),
            "# React\n",
        );
        let id = lab.id_at(&lab.profile_dir().join("rules/frontend/react.md"));
        let request = transfer_request(Operation::Duplicate, &id, Some(lab.work()), "react");
        let before = lab.everything();

        let check = lab.check_transfer(&request);

        let label = lab.label_of(&lab.work());
        let expected = format!("It would land outside {label}");
        assert_eq!(problems(&check), [("name", expected.as_str())]);
        assert_eq!(
            lab.plan_transfer(&request).unwrap_err().kind(),
            ErrorKind::Invalid
        );
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_relative_import_that_would_stop_resolving_warns_on_move_and_duplicate() {
        let mut lab = lab();
        let project = lab.fresh_project();
        let md = lab.id_of(Source::User, ItemType::ClaudeMd, "CLAUDE.md");
        let profile = lab.profile_dir();
        write(
            &profile.join("rules/linked.md"),
            "See below.\n\n@helpers/base.md\n",
        );
        write(&profile.join("rules/helpers/base.md"), "Base\n");
        let rule = lab.id_at(&profile.join("rules/linked.md"));
        let shared = place(PlaceKind::Project, project.clone());
        let warning = "Its relative imports won't resolve from the new place";

        for (operation, id, target, name) in [
            (Operation::Duplicate, &md, Some(shared.clone()), "ignored"),
            (Operation::Move, &md, Some(shared.clone()), ""),
            (Operation::Duplicate, &rule, Some(lab.work()), "linked"),
            (Operation::Move, &rule, Some(lab.work()), ""),
        ] {
            let check = lab.check_transfer(&transfer_request(operation, id, target, name));

            assert!(check.errors.is_empty(), "{operation:?}");
            assert!(
                check
                    .warning
                    .as_deref()
                    .is_some_and(|found| found.starts_with(warning)),
                "{operation:?}: {:?}",
                check.warning
            );
        }
    }

    #[test]
    fn no_import_warning_when_the_import_also_resolves_at_the_target_or_is_absolute() {
        let lab = lab();
        let profile = lab.profile_dir();
        let work = lab.work_dir();
        write(
            &profile.join("rules/linked.md"),
            "@helpers/base.md\n\n@~/x.md\n\n@/abs/y.md\n",
        );
        write(&profile.join("rules/helpers/base.md"), "Base\n");
        write(&work.join("rules/helpers/base.md"), "Base\n");
        let id = lab.id_at(&profile.join("rules/linked.md"));

        let check = lab.check_transfer(&transfer_request(
            Operation::Duplicate,
            &id,
            Some(lab.work()),
            "linked-copy",
        ));

        assert!(check.errors.is_empty());
        assert_eq!(check.warning, None);
    }

    // Rename

    #[test]
    fn the_rename_sheet_starts_on_the_current_name_which_is_not_yet_a_valid_new_one() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let form = lab.transfer_form(Operation::Rename, &id).unwrap();

        assert_eq!(form.title, "Rename Release notes");
        assert_eq!(form.action, "Rename");
        assert_eq!(form.name, "release-notes");
        assert!(form.name_editable);
        assert!(form.places.is_empty());
        assert_eq!(form.place, Some(lab.user()));
        assert_eq!(
            problems(&form.check),
            [("name", "That is its name already")]
        );
        assert_eq!(form.check.target, None);
    }

    #[test]
    fn renaming_a_skill_moves_its_folder_and_the_declared_name_follows() {
        let lab = lab();
        let skills = lab.profile_dir().join("skills");
        let original = read(&skills.join("release-notes/SKILL.md"));
        write(&skills.join("release-notes/.DS_Store"), "finder");
        let before = lab.everything();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let landing = lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Rename,
            &id,
            None,
            "release-brief",
        )));

        let mut expected = with_move(
            &before,
            "home/.claude/skills/release-notes",
            "home/.claude/skills/release-brief",
            &[".DS_Store"],
        );
        expected.insert(
            PathBuf::from("home/.claude/skills/release-brief/SKILL.md"),
            Some(
                original
                    .replacen("name: release-notes\n", "name: release-brief\n", 1)
                    .into_bytes(),
            ),
        );
        assert_eq!(lab.everything(), expected);
        assert_eq!(
            mode(&skills.join("release-brief/scripts/collect.sh")),
            0o755
        );
        assert_eq!(
            landing,
            Landing {
                path: skills.join("release-brief/SKILL.md"),
                profile: lab.profile_dir(),
                project: None,
                label: lab.label_of(&lab.user()),
                in_current: true,
                message: "Rename Release notes to release-brief".into(),
            }
        );
    }

    #[test]
    fn renaming_an_agent_changes_its_file_and_declared_name() {
        let lab = lab();
        let agents = lab.profile_dir().join("agents");
        let original = read(&agents.join("code-reviewer.md"));
        let id = lab.id_of(Source::User, ItemType::Agent, "code-reviewer");

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Rename,
            &id,
            None,
            "diff-reviewer",
        )));

        assert!(!agents.join("code-reviewer.md").exists());
        assert_eq!(
            read(&agents.join("diff-reviewer.md")),
            original.replacen("name: code-reviewer\n", "name: diff-reviewer\n", 1)
        );
        assert!(agents.join("test-writer.md").is_file());
    }

    #[test]
    fn renaming_a_rule_keeps_its_text_and_its_subfolder() {
        let lab = lab();
        let rules = lab.profile_dir().join("rules");
        write(
            &rules.join("frontend/react.md"),
            "# React\n\n- Hooks only.\n",
        );
        let react = lab.id_at(&rules.join("frontend/react.md"));
        let typescript = lab.id_of(Source::User, ItemType::Rule, "typescript.md");
        let original = read(&rules.join("typescript.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Rename,
            &react,
            None,
            "preact.md",
        )));
        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Rename,
            &typescript,
            None,
            "Type Script",
        )));

        assert!(!rules.join("frontend/react.md").exists());
        assert_eq!(
            read(&rules.join("frontend/preact.md")),
            "# React\n\n- Hooks only.\n"
        );
        assert!(!rules.join("typescript.md").exists());
        assert_eq!(read(&rules.join("Type Script.md")), original);
    }

    #[test]
    fn renaming_an_item_without_a_declared_name_leaves_its_text_alone() {
        let lab = lab();
        let agents = lab.profile_dir().join("agents");
        let text = "---\ndescription: Does a thing\n---\nBody\n";
        write(&agents.join("plain.md"), text);
        let id = lab.id_at(&agents.join("plain.md"));

        lab.apply(lab.plan_transfer(&transfer_request(Operation::Rename, &id, None, "plainer")));

        assert!(!agents.join("plain.md").exists());
        assert_eq!(read(&agents.join("plainer.md")), text);
    }

    #[test]
    fn renaming_a_skill_whose_frontmatter_does_not_parse_moves_it_without_touching_its_text() {
        let lab = lab();
        let skills = lab.profile_dir().join("skills");
        let original = read(&skills.join("sql-helper/SKILL.md"));
        let id = lab.id_at(&skills.join("sql-helper/SKILL.md"));

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Rename,
            &id,
            None,
            "query-helper",
        )));

        assert!(!skills.join("sql-helper").exists());
        assert_eq!(read(&skills.join("query-helper/SKILL.md")), original);
    }

    #[test]
    fn a_rename_needs_a_new_free_valid_name_and_nothing_is_replaced() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let too_long = "a".repeat(65);
        let before = lab.everything();

        for (name, error) in [
            ("release-notes", ("name", "That is its name already")),
            (
                "meeting-summary",
                ("name", "~/.claude/skills/meeting-summary already exists"),
            ),
            ("Release Brief", ("name", SLUG_RULE)),
            ("release-notes.md", ("name", SLUG_RULE)),
            ("", ("name", "Name is required")),
            (too_long.as_str(), ("name", "At most 64 characters")),
        ] {
            let request = transfer_request(Operation::Rename, &id, None, name);

            let check = lab.check_transfer(&request);

            assert_eq!(problems(&check), [error], "{name}");
            if error.1.ends_with("already exists") {
                assert!(check.target.is_some(), "{name}");
            } else {
                assert_eq!(check.target, None, "{name}");
            }
            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn renaming_to_a_name_used_by_a_rule_file_of_the_same_type_is_blocked() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Rule, "typescript.md");
        let before = lab.everything();

        for name in ["commit-messages", "commit-messages.md"] {
            let check = lab.check_transfer(&transfer_request(Operation::Rename, &id, None, name));

            assert_eq!(
                problems(&check),
                [("name", "~/.claude/rules/commit-messages.md already exists")],
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_claude_md_file_cannot_be_renamed() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::ClaudeMd, "CLAUDE.md");
        let request = transfer_request(Operation::Rename, &id, None, "NOTES.md");

        let form = lab.transfer_form(Operation::Rename, &id);
        let planned = lab.plan_transfer(&request);

        assert!(
            matches!(&form, Err(AppError::Invalid(message)) if message == "A CLAUDE.md file keeps its name"),
            "{form:?}"
        );
        assert_eq!(planned.unwrap_err().kind(), ErrorKind::Invalid);
        assert!(lab.profile_dir().join("CLAUDE.md").is_file());
    }

    #[test]
    fn the_review_of_a_rename_names_both_names() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Rule, "typescript.md");
        let name = lab.name_of(&id);

        let (plan, _) = lab
            .plan_transfer(&transfer_request(Operation::Rename, &id, None, "ts-style"))
            .unwrap();

        assert_eq!(plan.summary, format!("Rename {name} to ts-style"));
    }

    #[test]
    fn a_new_name_used_by_an_item_elsewhere_only_warns_and_the_item_itself_does_not_count() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Skill, "release-notes");

        let warned = lab.check_transfer(&transfer_request(
            Operation::Rename,
            &id,
            None,
            "pr-checklist",
        ));
        let calm = lab.check_transfer(&transfer_request(
            Operation::Rename,
            &id,
            None,
            "release-brief",
        ));

        assert!(warned.errors.is_empty());
        assert_eq!(
            warned.warning.as_deref(),
            Some(
                "A skill named pr-checklist is in review-kit already; Claude Code uses only one of them"
            )
        );
        assert_eq!(calm.warning, None);
    }

    // Convert

    #[test]
    fn the_convert_sheet_proposes_the_commands_name_and_the_skill_it_would_make() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Command, "standup");

        let form = lab.transfer_form(Operation::Convert, &id).unwrap();

        assert_eq!(form.title, "Convert Standup");
        assert_eq!(form.action, "Convert");
        assert_eq!(form.name, "standup");
        assert!(form.name_editable);
        assert!(form.places.is_empty());
        assert_eq!(
            form.check,
            OperationCheck {
                target: Some("~/.claude/skills/standup/SKILL.md".into()),
                errors: Vec::new(),
                warning: None,
            }
        );
    }

    #[test]
    fn converting_a_command_makes_a_skill_with_a_name_and_removes_the_command() {
        let lab = lab();
        let commands = lab.profile_dir().join("commands");
        let original = read(&commands.join("standup.md"));
        let id = lab.id_of(Source::User, ItemType::Command, "standup");

        let landing = lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Convert,
            &id,
            None,
            "standup",
        )));

        let skill = lab.profile_dir().join("skills/standup/SKILL.md");
        assert_eq!(
            read(&skill),
            original.replacen("---\n", "---\nname: standup\n", 1)
        );
        assert!(!commands.join("standup.md").exists());
        assert!(commands.is_dir());
        assert_eq!(
            landing,
            Landing {
                path: skill,
                profile: lab.profile_dir(),
                project: None,
                label: lab.label_of(&lab.user()),
                in_current: true,
                message: "Convert Standup to a skill".into(),
            }
        );
    }

    #[test]
    fn a_command_without_frontmatter_gets_a_description_from_its_first_line() {
        let lab = lab();
        let nested = lab.profile_dir().join("commands/git/status.md");
        write(&nested, "Show the repository status.\nThen summarize it.\n");
        let id = lab.id_at(&nested);

        lab.apply(lab.plan_transfer(&transfer_request(
            Operation::Convert,
            &id,
            None,
            "git-status",
        )));

        assert_eq!(
            read(&lab.profile_dir().join("skills/git-status/SKILL.md")),
            "---\nname: git-status\ndescription: Show the repository status.\n---\n\nShow the repository status.\nThen summarize it.\n"
        );
        assert!(!lab.profile_dir().join("commands/git").exists());
        assert!(lab.profile_dir().join("commands/standup.md").is_file());
    }

    #[test]
    fn only_a_command_converts_to_a_skill() {
        let lab = lab();
        let before = lab.everything();

        for id in [
            lab.id_of(Source::User, ItemType::Skill, "release-notes"),
            lab.id_of(Source::User, ItemType::Agent, "code-reviewer"),
            lab.id_of(Source::User, ItemType::Rule, "typescript.md"),
        ] {
            let form = lab.transfer_form(Operation::Convert, &id);
            let planned =
                lab.plan_transfer(&transfer_request(Operation::Convert, &id, None, "demo"));

            assert!(
                matches!(&form, Err(AppError::Invalid(message)) if message == "Only a command converts to a skill"),
                "{id}: {form:?}"
            );
            assert_eq!(planned.unwrap_err().kind(), ErrorKind::Invalid, "{id}");
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_command_with_broken_frontmatter_is_flagged_on_its_name_and_refused_when_planned() {
        let lab = lab();
        let broken = lab.profile_dir().join("commands/broken.md");
        write(
            &broken,
            "---\ndescription: \"Explains a slow query\nmodel: [haiku\n---\n\nBody\n",
        );
        let id = lab.id_at(&broken);
        let before = lab.everything();

        let request = transfer_request(Operation::Convert, &id, None, "broken");

        let form = lab.transfer_form(Operation::Convert, &id).unwrap();
        let check = lab.check_transfer(&request);
        let planned = lab.plan_transfer(&request);

        let unparsed = [(
            "name",
            "Its frontmatter doesn't parse; fix it before converting",
        )];
        assert_eq!(problems(&form.check), unparsed);
        assert_eq!(problems(&check), unparsed);
        assert!(
            matches!(&planned, Err(AppError::InvalidField { field, message })
                if field == "name" && message == unparsed[0].1),
            "{planned:?}"
        );
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn a_nested_commands_default_skill_name_carries_its_folders() {
        let lab = lab();
        let nested = lab.profile_dir().join("commands/git/status.md");
        write(&nested, "Show the repository status.\n");
        let id = lab.id_at(&nested);

        let form = lab.transfer_form(Operation::Convert, &id).unwrap();

        assert_eq!(form.name, "git-status");
        assert_eq!(
            form.check.target.as_deref(),
            Some("~/.claude/skills/git-status/SKILL.md")
        );
    }

    #[test]
    fn converting_needs_a_valid_free_skill_name() {
        let lab = lab();
        let id = lab.id_of(Source::User, ItemType::Command, "standup");
        fs::create_dir_all(lab.profile_dir().join("skills/taken")).unwrap();
        let before = lab.everything();

        for (name, error) in [
            ("Stand Up", ("name", SLUG_RULE)),
            ("", ("name", "Name is required")),
            (
                "meeting-summary",
                ("name", "~/.claude/skills/meeting-summary already exists"),
            ),
            ("taken", ("name", "~/.claude/skills/taken already exists")),
        ] {
            let request = transfer_request(Operation::Convert, &id, None, name);

            let check = lab.check_transfer(&request);

            assert_eq!(problems(&check), [error], "{name}");
            assert_eq!(
                lab.plan_transfer(&request).unwrap_err().kind(),
                ErrorKind::Invalid,
                "{name}"
            );
        }
        assert_eq!(lab.everything(), before);
    }

    // Refusals

    #[test]
    fn items_the_owner_does_not_keep_cannot_be_moved_renamed_or_converted() {
        let lab = lab();
        write(
            &lab.profile_dir()
                .join("skills/synced/org/shared-skill/SKILL.md"),
            "---\nname: shared-skill\ndescription: Shared by the team\n---\n\nBody\n",
        );
        let ids = [
            lab.id_where(|item| {
                matches!(item.source, Source::Plugin { .. }) && item.item_type == ItemType::Skill
            }),
            lab.id_where(|item| {
                matches!(item.source, Source::Plugin { .. }) && item.item_type == ItemType::Agent
            }),
            lab.id_where(|item| {
                item.source == Source::Managed && item.item_type == ItemType::ClaudeMd
            }),
            lab.id_where(|item| item.source == Source::Synced),
        ];
        let before = lab.everything();

        for id in &ids {
            for (operation, place, name) in [
                (Operation::Move, Some(lab.work()), ""),
                (Operation::Rename, None, "renamed"),
                (Operation::Convert, None, "converted"),
            ] {
                let request = transfer_request(operation, id, place, name);

                assert_eq!(
                    lab.transfer_form(operation, id).unwrap_err().kind(),
                    ErrorKind::ReadOnly,
                    "{operation:?} {id}"
                );
                assert_eq!(
                    lab.plan_transfer(&request).unwrap_err().kind(),
                    ErrorKind::ReadOnly,
                    "{operation:?} {id}"
                );
            }
        }
        assert_eq!(lab.everything(), before);
    }

    #[test]
    fn rows_that_are_not_files_of_a_movable_type_are_refused() {
        let lab = lab_in(Project::Northwind);
        let note = lab.id_where(|item| item.item_type == ItemType::MemoryNote);
        let settings = lab.id_of(Source::User, ItemType::Settings, "settings.json");
        let before = lab.everything();

        for (id, noun) in [(&note, "Memory notes"), (&settings, "Settings files")] {
            assert!(
                matches!(
                    lab.transfer_form(Operation::Move, id),
                    Err(AppError::Invalid(message))
                        if message == format!("{noun} can't be copied or moved; edit its file in Files mode")
                ),
                "{noun}"
            );
        }
        for id in [note, settings] {
            for operation in [
                Operation::Duplicate,
                Operation::Move,
                Operation::Rename,
                Operation::Convert,
            ] {
                assert_eq!(
                    lab.transfer_form(operation, &id).unwrap_err().kind(),
                    ErrorKind::Invalid,
                    "{operation:?} {id}"
                );
            }
        }
        for operation in [Operation::Move, Operation::Rename, Operation::Convert] {
            assert_eq!(
                lab.transfer_form(operation, "user/skill/nothing")
                    .unwrap_err()
                    .kind(),
                ErrorKind::NotFound,
                "{operation:?}"
            );
        }
        assert_eq!(
            lab.transfer_form(Operation::Duplicate, "user/skill/nothing")
                .unwrap_err()
                .kind(),
            ErrorKind::Invalid
        );
        assert_eq!(lab.everything(), before);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn while_the_real_files_are_read_only_nothing_is_offered_or_planned() {
        let lab = lab_in(Project::Northwind);
        let skill = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let command = lab.id_of(Source::User, ItemType::Command, "standup");
        let row = folder_row(&lab.profile_dir().join("rules"));
        let real = ClaudePaths::for_build(Path::new("/unused"), lab.world.paths().home(), true);
        let refuse = FileWriter::new(WritePolicy::refuse_all());
        let item = new_item_request(ItemType::Skill, lab.user(), "demo", "Does a thing");
        let file = NewFileRequest {
            row: row.clone(),
            name: "notes.txt".into(),
        };
        let before = lab.everything();

        lab.with_paths(&real, &refuse, |context| {
            let mut results: Vec<(String, AppResult<()>)> = vec![
                (
                    "new item form".into(),
                    new_item::form(context, &NewItemHint::default()).map(drop),
                ),
                (
                    "new item check".into(),
                    new_item::check(context, &item).map(drop),
                ),
                (
                    "new item plan".into(),
                    new_item::plan(context, &item).map(drop),
                ),
                (
                    "new file form".into(),
                    new_file::form(context, &row).map(drop),
                ),
                (
                    "new file check".into(),
                    new_file::check(context, &file).map(drop),
                ),
                (
                    "new file plan".into(),
                    new_file::plan(context, &file).map(drop),
                ),
            ];
            for operation in [
                Operation::Duplicate,
                Operation::Move,
                Operation::Rename,
                Operation::Convert,
            ] {
                let id = if operation == Operation::Convert {
                    &command
                } else {
                    &skill
                };
                let request = transfer_request(operation, id, Some(lab.work()), "demo");
                results.push((
                    format!("{operation:?} form"),
                    transfer::form(context, operation, id).map(drop),
                ));
                results.push((
                    format!("{operation:?} check"),
                    transfer::check(context, &request).map(drop),
                ));
                results.push((
                    format!("{operation:?} plan"),
                    transfer::plan(context, &request).map(drop),
                ));
            }
            for (what, result) in results {
                assert_eq!(result.unwrap_err().kind(), ErrorKind::ReadOnly, "{what}");
            }
        });
        assert_eq!(lab.everything(), before);
    }

    // Landing

    fn landing_in(profile: &str, project: Option<&str>, label: &str) -> Landing {
        Landing {
            path: PathBuf::from("/w/x.md"),
            profile: PathBuf::from(profile),
            project: project.map(PathBuf::from),
            label: label.into(),
            in_current: false,
            message: String::new(),
        }
    }

    #[test]
    fn a_landing_is_judged_against_the_open_environment_and_the_toast_names_the_place_when_elsewhere()
     {
        let open = Selection {
            profile: PathBuf::from("/w/home/.claude"),
            project: Some(PathBuf::from("/w/app")),
        };

        for (landing, summary, in_current, message) in [
            (
                landing_in("/w/home/.claude", Some("/w/app"), "User · Default"),
                "New skill demo",
                true,
                "New skill demo",
            ),
            (
                landing_in("/w/home/.claude-work", Some("/w/app"), "User · Work"),
                "New skill demo",
                false,
                "New skill demo in User · Work",
            ),
            (
                landing_in("/w/home/.claude", Some("/w/other"), "Project · other"),
                "Move Demo to Project · other",
                false,
                "Move Demo to Project · other",
            ),
            (
                landing_in("/w/home/.claude", None, "Project · app"),
                "New skill demo",
                false,
                "New skill demo in Project · app",
            ),
        ] {
            let judged = landing.clone().judged(&open, summary);

            assert_eq!(judged.in_current, in_current, "{summary} {}", landing.label);
            assert_eq!(judged.message, message, "{summary} {}", landing.label);
            assert_eq!(judged.path, landing.path);
        }
    }

    #[test]
    fn after_applying_the_landing_is_judged_again_and_a_missing_one_is_an_internal_error() {
        let landing = landing_in("/w/home/.claude-work", None, "User · Work");
        let work_open = Selection {
            profile: PathBuf::from("/w/home/.claude-work"),
            project: None,
        };
        let default_open = Selection {
            profile: PathBuf::from("/w/home/.claude"),
            project: None,
        };

        let here =
            Landing::after_apply(Some(landing.clone()), &work_open, "Duplicate Demo").unwrap();
        let away = Landing::after_apply(Some(landing), &default_open, "Duplicate Demo").unwrap();
        let none = Landing::after_apply(None, &work_open, "Duplicate Demo");

        assert_eq!(
            (here.in_current, here.message.as_str()),
            (true, "Duplicate Demo")
        );
        assert_eq!(
            (away.in_current, away.message.as_str()),
            (false, "Duplicate Demo in User · Work")
        );
        assert!(matches!(none, Err(AppError::Internal(_))), "{none:?}");
    }

    #[test]
    fn the_landing_row_is_the_item_of_the_file_or_else_its_file_row() {
        let lab = lab();
        let skill = lab.profile_dir().join("skills/release-notes/SKILL.md");
        let notes = lab.profile_dir().join("notes/writing-style.md");

        let (item_row, file_row, expected_item) = lab.with(|context| {
            let environment = context.detail.environment;
            let item = environment
                .items
                .iter()
                .find(|item| item.path.as_deref() == Some(skill.as_path()))
                .map(|item| go_to_item(item, false))
                .expect("the skill");
            (
                landing_row(environment, &skill),
                landing_row(environment, &notes),
                item,
            )
        });

        assert_eq!(
            item_row,
            LandingRow::Item {
                item: expected_item
            }
        );
        assert_eq!(
            file_row,
            LandingRow::File {
                mode: SidebarMode::Files,
                sidebar: SidebarSelection::Environment,
                selected: file_id(&notes),
            }
        );
        let json = serde_json::to_value(&file_row).unwrap();
        assert_eq!(json["kind"], "file");
        assert_eq!(json["selected"], file_id(&notes));
        assert_eq!(serde_json::to_value(&item_row).unwrap()["kind"], "item");
    }

    // The pages' contract

    #[test]
    fn the_pages_requests_are_read_by_their_camel_case_names() {
        let item: NewItemRequest = serde_json::from_value(serde_json::json!({
            "type": "outputStyle",
            "place": { "kind": "projectLocal", "root": "/p" },
            "name": "terse",
            "description": "",
            "paths": ["a/**"],
        }))
        .unwrap();
        let hint: NewItemHint = serde_json::from_value(serde_json::json!({ "row": "r" })).unwrap();
        let empty_hint: NewItemHint = serde_json::from_value(serde_json::json!({})).unwrap();
        let transfer: TransferRequest = serde_json::from_value(serde_json::json!({
            "operation": "convert",
            "id": "i",
            "place": null,
            "name": "n",
        }))
        .unwrap();
        let file: NewFileRequest =
            serde_json::from_value(serde_json::json!({ "row": "folder:/x", "name": "a.md" }))
                .unwrap();

        assert_eq!(
            item,
            NewItemRequest {
                item_type: ItemType::OutputStyle,
                place: place(PlaceKind::ProjectLocal, PathBuf::from("/p")),
                name: "terse".into(),
                description: String::new(),
                paths: vec!["a/**".into()],
            }
        );
        assert_eq!(
            hint,
            NewItemHint {
                row: Some("r".into()),
                group: None,
            }
        );
        assert_eq!(empty_hint, NewItemHint::default());
        assert_eq!(
            transfer,
            transfer_request(Operation::Convert, "i", None, "n")
        );
        assert_eq!(
            file,
            NewFileRequest {
                row: "folder:/x".into(),
                name: "a.md".into(),
            }
        );
    }

    #[test]
    fn the_pages_replies_use_camel_case_names() {
        let check = OperationCheck {
            target: Some("~/x".into()),
            errors: vec![FieldError::new("name", "Name is required")],
            warning: None,
        };
        let landing = Landing {
            path: PathBuf::from("/p/x.md"),
            profile: PathBuf::from("/p"),
            project: None,
            label: "User · Default".into(),
            in_current: true,
            message: "New skill demo".into(),
        };
        let info = places::PlaceInfo {
            place: place(PlaceKind::User, PathBuf::from("/p")),
            label: "User · Default".into(),
            display_path: "~/.claude".into(),
            current: true,
            claude_md_only: false,
        };

        assert_eq!(
            serde_json::to_value(&check).unwrap(),
            serde_json::json!({
                "target": "~/x",
                "errors": [{ "field": "name", "message": "Name is required" }],
                "warning": null,
            })
        );
        assert_eq!(
            serde_json::to_value(&landing).unwrap(),
            serde_json::json!({
                "path": "/p/x.md",
                "profile": "/p",
                "project": null,
                "label": "User · Default",
                "inCurrent": true,
                "message": "New skill demo",
            })
        );
        assert_eq!(
            serde_json::to_value(&info).unwrap(),
            serde_json::json!({
                "place": { "kind": "user", "root": "/p" },
                "label": "User · Default",
                "displayPath": "~/.claude",
                "current": true,
                "claudeMdOnly": false,
            })
        );
    }

    #[test]
    fn the_sheets_forms_use_the_documented_keys() {
        let lab = lab();
        let skill = lab.id_of(Source::User, ItemType::Skill, "release-notes");
        let keys = |value: serde_json::Value| -> Vec<String> {
            let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        };

        let item = lab
            .with(|context| new_item::form(context, &NewItemHint::default()))
            .unwrap();
        let file = lab
            .with(|context| new_file::form(context, &folder_row(&lab.profile_dir())))
            .unwrap();
        let transfer = lab.transfer_form(Operation::Duplicate, &skill).unwrap();

        assert_eq!(
            keys(serde_json::to_value(&item).unwrap()),
            ["check", "place", "places", "type", "types"]
        );
        assert_eq!(
            keys(serde_json::to_value(&file).unwrap()),
            ["check", "displayFolder", "folder", "row"]
        );
        assert_eq!(
            keys(serde_json::to_value(&transfer).unwrap()),
            [
                "action",
                "check",
                "id",
                "name",
                "nameEditable",
                "operation",
                "place",
                "places",
                "title"
            ]
        );
        assert_eq!(
            serde_json::to_value(&transfer).unwrap()["operation"],
            "duplicate"
        );
        assert_eq!(
            serde_json::to_value(&item.types[3]).unwrap(),
            serde_json::json!({ "type": "outputStyle", "label": "Output style" })
        );
    }
}
