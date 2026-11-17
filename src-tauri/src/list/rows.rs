//! The list's rows: items with their cost and why they are grayed, the imports below a CLAUDE.md, rule or memory
//! note, and the file tree's folders and files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Icon, ListRow, Places, RowKind};
use crate::cost::{self, Category, ContentKind};
use crate::edits::ops::offered;
use crate::environment::{EnvItem, Environment, ItemState};
use crate::scan::{Import, ImportState, Item, ItemType, MAX_IMPORT_HOPS, Scan, Source, type_info};

/// What a file that no item stands for says.
pub const NOT_LOADED: &str = "Not loaded automatically; Claude reads it only when pointed to it";

/// The environment's items, looked up by id and by file.
pub struct RowContext<'a> {
    pub environment: &'a Environment,
    scanned: HashMap<&'a str, &'a Item>,
    by_path: HashMap<&'a Path, Vec<&'a EnvItem>>,
}

impl<'a> RowContext<'a> {
    pub fn new(environment: &'a Environment, scan: &'a Scan) -> Self {
        let mut by_path: HashMap<&Path, Vec<&EnvItem>> = HashMap::new();
        for item in &environment.items {
            if let Some(path) = &item.path {
                by_path.entry(path.as_path()).or_default().push(item);
            }
        }
        Self {
            environment,
            scanned: scan.by_id(),
            by_path,
        }
    }

    /// The items that live in `path` (a settings file holds its hooks too).
    pub fn items_in(&self, path: &Path) -> &[&'a EnvItem] {
        self.by_path.get(path).map(Vec::as_slice).unwrap_or(&[])
    }

    fn item(&self, id: &str) -> Option<&'a EnvItem> {
        self.environment.items.iter().find(|item| item.id == id)
    }

    /// The item's row, then (for CLAUDE.md files, rules and memory notes) its imports nested below it.
    pub fn item_rows(&self, item: &EnvItem, with_imports: bool) -> Vec<ListRow> {
        let mut rows = vec![self.item_row(item)];
        if with_imports && let Some(scanned) = self.scanned.get(item.id.as_str()) {
            let places = Places {
                item: None,
                ..item_places(item)
            };
            let category = cost::category_of(item.item_type);
            rows.extend(
                nested_imports(&item.id, &scanned.imports)
                    .iter()
                    .map(|nested| import_row(nested, &places, category)),
            );
        }
        rows
    }

    pub fn item_row(&self, item: &EnvItem) -> ListRow {
        let reason = self.reason(item);
        ListRow {
            id: item.id.clone(),
            path: item.path.clone(),
            kind: RowKind::Item,
            icon: type_icon(item.item_type),
            name: item.name.clone(),
            detail: reason.clone().unwrap_or_else(|| slug_unless_name(item)),
            depth: 0,
            figure: figure(item.cost.every_session, item.cost.when_used),
            when_used: when_used(item.cost.when_used),
            dimmed: reason.is_some(),
            tooltip: tooltip(&[&item.description, reason.as_deref().unwrap_or("")]),
            places: item_places(item),
            operations: offered(Some(item.item_type)),
            category: cost::category_of(item.item_type),
        }
    }

    /// Why the item doesn't load, with the winner named for a shadowed one.
    fn reason(&self, item: &EnvItem) -> Option<String> {
        state_reason(
            item,
            item.shadowed_by.as_deref().and_then(|id| self.item(id)),
        )
    }

    /// A file of the tree: what its items cost, or the note that nothing loads it.
    pub fn file_row(&self, path: &Path, name: String, depth: u32, location: &str) -> ListRow {
        let items = self.items_in(path);
        let id = file_id(path);
        let Some(first) = items.first() else {
            return unlisted_file_row(path, name, depth, location);
        };
        let (every_session, when_used_sum) = path_cost(self, path);
        let reasons: Vec<String> = items.iter().filter_map(|item| self.reason(item)).collect();
        let dimmed = reasons.len() == items.len();
        let mut labels: Vec<&str> = items
            .iter()
            .map(|item| type_info(item.item_type).label)
            .collect();
        labels.dedup();
        let descriptions: Vec<&str> = items.iter().map(|item| item.description.as_str()).collect();
        ListRow {
            id: id.clone(),
            path: Some(path.to_path_buf()),
            kind: RowKind::File,
            icon: type_icon(first.item_type),
            name,
            detail: if dimmed {
                reasons[0].clone()
            } else {
                labels.join(", ")
            },
            depth,
            figure: figure(every_session, when_used_sum),
            when_used: when_used(when_used_sum),
            dimmed,
            tooltip: tooltip(&[&descriptions.join("\n"), &reasons.join("\n")]),
            places: Places {
                file: Some(id),
                ..item_places(first)
            },
            operations: offered(Some(first.item_type)),
            category: cost::category_of(first.item_type),
        }
    }
}

/// A file no item stands for: no cost, and the note that nothing loads it.
fn unlisted_file_row(path: &Path, name: String, depth: u32, location: &str) -> ListRow {
    let id = file_id(path);
    ListRow {
        id: id.clone(),
        path: Some(path.to_path_buf()),
        kind: RowKind::File,
        icon: Icon::File,
        name,
        detail: NOT_LOADED.into(),
        depth,
        figure: String::new(),
        when_used: None,
        dimmed: false,
        tooltip: Some(NOT_LOADED.into()),
        places: Places {
            sources: Some(location.into()),
            files: Some(location.into()),
            file: Some(id),
            ..Places::default()
        },
        operations: offered(None),
        category: None,
    }
}

/// What the items in `path` add while they load: (every session, when used).
pub fn path_cost(context: &RowContext, path: &Path) -> (u32, u32) {
    context
        .items_in(path)
        .iter()
        .map(|item| active_cost(item))
        .fold((0, 0), |sum, cost| (sum.0 + cost.0, sum.1 + cost.1))
}

/// What an item adds while it loads: (every session, when used).
pub fn active_cost(item: &EnvItem) -> (u32, u32) {
    if item.state == ItemState::Active {
        (item.cost.every_session, item.cost.when_used)
    } else {
        (0, 0)
    }
}

pub fn folder_row(path: &Path, name: String, depth: u32, files: u32) -> ListRow {
    ListRow {
        id: format!("folder:{}", path.display()),
        path: Some(path.to_path_buf()),
        kind: RowKind::Folder,
        icon: Icon::Folder,
        name,
        detail: String::new(),
        depth,
        figure: files.to_string(),
        when_used: None,
        dimmed: false,
        tooltip: None,
        places: Places::default(),
        operations: Vec::new(),
        category: None,
    }
}

/// Why an item doesn't load, with `winner` named for a shadowed one.
pub fn state_reason(item: &EnvItem, winner: Option<&EnvItem>) -> Option<String> {
    match item.state {
        ItemState::Active => None,
        ItemState::Shadowed => Some(match winner {
            Some(winner) => format!("Shadowed by {} ({})", winner.name, winner.source_label),
            None => "Shadowed".into(),
        }),
        ItemState::NeedsApproval => Some("Waiting for approval in Claude Code".into()),
        ItemState::InactiveStyle => Some("Not the chosen output style".into()),
    }
}

/// Why an import doesn't load.
pub fn import_problem(state: ImportState) -> Option<String> {
    match state {
        ImportState::Loaded => None,
        ImportState::Missing => Some("Missing".into()),
        ImportState::Unreadable => Some("Can't read it".into()),
        ImportState::TooDeep => Some(format!(
            "Not loaded: Claude Code follows imports only {MAX_IMPORT_HOPS} deep"
        )),
    }
}

pub fn file_id(path: &Path) -> String {
    format!("file:{}", path.display())
}

/// The row of an import below the row `parent_row`.
pub fn import_row_id(parent_row: &str, path: &Path) -> String {
    format!("import:{parent_row}:{}", path.display())
}

/// An import with its row id and how deep it nests below the item (0 for the item's own imports).
pub struct NestedImport<'a> {
    pub depth: u32,
    pub row_id: String,
    pub import: &'a Import,
}

/// Every import below the row `parent_row`, depth first. Only loaded imports have imports of their own.
pub fn nested_imports<'a>(parent_row: &str, imports: &'a [Import]) -> Vec<NestedImport<'a>> {
    let mut found = Vec::new();
    collect_nested(parent_row, imports, 0, &mut found);
    found
}

fn collect_nested<'a>(
    parent_row: &str,
    imports: &'a [Import],
    depth: u32,
    found: &mut Vec<NestedImport<'a>>,
) {
    for import in imports {
        let row_id = import_row_id(parent_row, &import.path);
        found.push(NestedImport {
            depth,
            row_id: row_id.clone(),
            import,
        });
        collect_nested(&row_id, &import.imports, depth + 1, found);
    }
}

/// An import's row, nested below the item whose `places` and `category` it takes.
fn import_row(nested: &NestedImport, places: &Places, category: Option<Category>) -> ListRow {
    let import = nested.import;
    let problem = import_problem(import.state);
    let tokens = cost::estimate(&import.text, ContentKind::Prose);
    ListRow {
        id: nested.row_id.clone(),
        path: Some(import.path.clone()),
        kind: RowKind::Import,
        icon: Icon::Import,
        name: import.reference.clone(),
        detail: problem.clone().unwrap_or_else(|| file_name(&import.path)),
        depth: nested.depth + 1,
        figure: if problem.is_some() {
            String::new()
        } else {
            cost::compact(tokens)
        },
        when_used: None,
        dimmed: problem.is_some(),
        tooltip: tooltip(&[
            &import.path.display().to_string(),
            problem.as_deref().unwrap_or(""),
        ]),
        places: Places {
            file: Some(file_id(&import.path)),
            ..places.clone()
        },
        operations: Vec::new(),
        category,
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Where an item's row lives in each mode.
pub fn item_places(item: &EnvItem) -> Places {
    let location = location_key(&item.source);
    Places {
        sources: Some(item.source.key()),
        types: Some(type_info(item.item_type).id.into()),
        files: location.clone(),
        item: Some(item.id.clone()),
        file: location.and(item.path.as_deref().map(file_id)),
    }
}

/// The Files mode location of a source's files; connectors have none.
pub fn location_key(source: &Source) -> Option<String> {
    (*source != Source::Connectors).then(|| source.key())
}

/// The slug, unless it only repeats the name (`CLAUDE.md`, `Stop`).
fn slug_unless_name(item: &EnvItem) -> String {
    if item.slug.eq_ignore_ascii_case(&item.name) {
        String::new()
    } else {
        item.slug.clone()
    }
}

/// The every-session cost; nothing for what never reaches the context.
fn figure(every_session: u32, when_used: u32) -> String {
    if every_session == 0 && when_used == 0 {
        String::new()
    } else {
        cost::compact(every_session)
    }
}

fn when_used(tokens: u32) -> Option<String> {
    (tokens > 0).then(|| format!("+{} when used", cost::compact(tokens)))
}

fn tooltip(parts: &[&str]) -> Option<String> {
    let text: Vec<&str> = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect();
    (!text.is_empty()).then(|| text.join("\n"))
}

pub fn type_icon(item_type: ItemType) -> Icon {
    match item_type {
        ItemType::ClaudeMd => Icon::ClaudeMd,
        ItemType::Rule => Icon::Rule,
        ItemType::Skill => Icon::Skill,
        ItemType::Agent => Icon::Agent,
        ItemType::Command => Icon::Command,
        ItemType::Hook => Icon::Hook,
        ItemType::McpServer => Icon::McpServer,
        ItemType::OutputStyle => Icon::OutputStyle,
        ItemType::Settings => Icon::Settings,
        ItemType::MemoryNote => Icon::MemoryNote,
    }
}

pub fn source_icon(source: &Source) -> Icon {
    match source {
        Source::Managed => Icon::Managed,
        Source::Synced => Icon::Synced,
        Source::User => Icon::User,
        Source::Project => Icon::Project,
        Source::ProjectLocal => Icon::ProjectLocal,
        Source::Memory => Icon::Memory,
        Source::Plugin { .. } => Icon::Plugin,
        Source::Connectors => Icon::Connectors,
    }
}

/// How a type's items load, shared by its rows under the group header.
pub fn type_note(item_type: ItemType) -> &'static str {
    match item_type {
        ItemType::ClaudeMd => "Load every session",
        ItemType::Rule => "Load every session, or when matching files are read",
        ItemType::Skill | ItemType::Agent | ItemType::Command => {
            "Descriptions load every session, the rest when used"
        }
        ItemType::Hook => "Run on events; not loaded into context",
        ItemType::McpServer => "Tool lists load every session",
        ItemType::OutputStyle => "The chosen style loads every session",
        ItemType::Settings => "Not loaded into context",
        ItemType::MemoryNote => "The index loads every session, notes when used",
    }
}

/// The Connectors' note while `claude mcp list` hasn't answered.
pub const CONNECTORS_PENDING: &str = "Checking MCP servers…";

/// What a source is, shared by its rows under the group header.
pub fn source_note(source: &Source, environment: &Environment) -> String {
    match source {
        Source::Managed => "Set by your organization · read-only".into(),
        Source::Synced => "From your Claude account · read-only".into(),
        Source::User => environment.profile.display_path.clone(),
        Source::Project => environment
            .project
            .as_ref()
            .map(|project| project.display_path.clone())
            .unwrap_or_default(),
        Source::ProjectLocal => "Only you · not shared".into(),
        Source::Memory => "Notes Claude keeps for this project".into(),
        Source::Plugin { .. } => "Plugin · read-only".into(),
        Source::Connectors if environment.connectors_pending => CONNECTORS_PENDING.into(),
        Source::Connectors => "From claude mcp list".into(),
    }
}

/// `path` relative to `root`; `None` outside it.
pub fn relative(root: &Path, path: &Path) -> Option<PathBuf> {
    path.strip_prefix(root).ok().map(Path::to_path_buf)
}
