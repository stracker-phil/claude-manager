//! What a scan finds: items, where they come from, their imports, and the problems met on the way.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::types::type_info;

/// The kinds of things Claude Code loads; `types::TYPES` describes each.
#[derive(Serialize, Deserialize, TS, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ItemType {
    ClaudeMd,
    Rule,
    Skill,
    Agent,
    /// A legacy command; Claude Code merges commands into skills.
    Command,
    Hook,
    McpServer,
    OutputStyle,
    Settings,
    MemoryNote,
}

/// Where an item comes from.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Source {
    /// Deployed by an administrator, or pushed to the profile by the organization.
    Managed,
    /// Skills and plugins from the claude.ai account, including ones the organization shares.
    Synced,
    /// The profile.
    User,
    /// The project's shared files.
    Project,
    /// Project (Only You): `CLAUDE.local.md`, local settings and local MCP servers.
    ProjectLocal,
    /// The notes Claude keeps for the project in the profile.
    Memory,
    /// An enabled plugin, by its id (`name@marketplace`).
    Plugin { id: String },
    /// MCP servers only `claude mcp list` knows, claude.ai connectors among them.
    Connectors,
}

impl Source {
    /// Stable within an item id: `user`, `plugin:review-kit@example-tools`, ….
    pub fn key(&self) -> String {
        match self {
            Source::Managed => "managed".into(),
            Source::Synced => "synced".into(),
            Source::User => "user".into(),
            Source::Project => "project".into(),
            Source::ProjectLocal => "project-local".into(),
            Source::Memory => "memory".into(),
            Source::Plugin { id } => format!("plugin:{id}"),
            Source::Connectors => "connectors".into(),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Source::Managed => "Managed".into(),
            Source::Synced => "Synced".into(),
            Source::User => "User".into(),
            Source::Project => "Project".into(),
            Source::ProjectLocal => "Project (Only You)".into(),
            Source::Memory => "Memory".into(),
            Source::Plugin { id } => id.split('@').next().unwrap_or(id).to_string(),
            Source::Connectors => "Connectors".into(),
        }
    }

    /// The app never writes these: they belong to the organization, the claude.ai account, a plugin or Claude
    /// Code itself.
    pub fn read_only(&self) -> bool {
        matches!(
            self,
            Source::Managed | Source::Synced | Source::Plugin { .. } | Source::Connectors
        )
    }
}

/// One frontmatter field as written in the file.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct Field {
    pub key: String,
    #[ts(type = "unknown")]
    pub value: Value,
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ImportState {
    Loaded,
    Missing,
    Unreadable,
    /// Claude Code follows imports only so many hops deep.
    TooDeep,
}

/// An `@path` line of a CLAUDE.md, rule or memory note, resolved; its own imports nested.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Import {
    /// As written, without the `@`.
    pub reference: String,
    pub path: PathBuf,
    pub state: ImportState,
    /// The imported file's text; empty unless `Loaded`.
    pub text: String,
    pub imports: Vec<Import>,
}

/// One thing Claude Code loads, or may load, into a session.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Stable across scans: source, type and the file (plus the entry inside a JSON file).
    pub id: String,
    #[serde(rename = "type")]
    pub item_type: ItemType,
    pub source: Source,
    /// What rows show: "Release notes", "PostToolUse · Edit|Write".
    pub name: String,
    /// How Claude Code addresses it: `release-notes`, `review-kit:pr-checklist`, `CLAUDE.md`.
    pub slug: String,
    /// The file it lives in; `None` for connectors.
    pub path: Option<PathBuf>,
    /// A skill's other files, below its folder.
    pub extra_files: Vec<PathBuf>,
    pub description: String,
    /// Frontmatter in schema order, then unknown fields in file order.
    pub fields: Vec<Field>,
    /// The Markdown after the frontmatter, as written.
    pub body: String,
    /// The JSON entry of a hook, MCP server or settings file, or what `claude mcp list` reported.
    #[ts(type = "unknown")]
    pub config: Option<Value>,
    pub imports: Vec<Import>,
    /// A rule's `paths` globs; empty means it loads in every session.
    pub paths: Vec<String>,
    pub read_only: bool,
    /// Something Claude Code does differently from what the file suggests.
    pub notice: Option<String>,
    /// Where a synced skill came from.
    pub origin: Option<String>,
    /// Last change of the file, in milliseconds since the epoch; memory notes only.
    #[ts(type = "number | null")]
    pub modified: Option<i64>,
}

impl Item {
    /// An item with the identity filled in and everything else empty.
    pub fn new(source: Source, item_type: ItemType, key: &str, slug: String, name: String) -> Self {
        Self {
            id: format!("{}/{}/{key}", source.key(), type_info(item_type).id),
            item_type,
            read_only: source.read_only(),
            source,
            name,
            slug,
            path: None,
            extra_files: Vec::new(),
            description: String::new(),
            fields: Vec::new(),
            body: String::new(),
            config: None,
            imports: Vec::new(),
            paths: Vec::new(),
            notice: None,
            origin: None,
            modified: None,
        }
    }

    /// An item of a file, keyed by its path.
    pub fn for_file(
        source: Source,
        item_type: ItemType,
        path: &Path,
        slug: String,
        name: String,
    ) -> Self {
        Self {
            path: Some(path.to_path_buf()),
            ..Self::new(source, item_type, &path.to_string_lossy(), slug, name)
        }
    }

    pub fn field(&self, key: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|field| field.key == key)
            .map(|field| &field.value)
    }
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ProblemKind {
    Unreadable,
    InvalidFrontmatter,
    InvalidJson,
    BrokenImport,
    /// `claude mcp list` failed or timed out.
    ConnectorsUnavailable,
}

/// Something wrong with one file; the scan goes on without it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// The broken file; `None` for connectors.
    pub path: Option<PathBuf>,
    pub kind: ProblemKind,
    pub message: String,
    /// The item it belongs to, when the file still made one.
    pub item: Option<String>,
}

impl Problem {
    pub fn new(path: &Path, kind: ProblemKind, message: impl Into<String>) -> Self {
        Self {
            path: Some(path.to_path_buf()),
            kind,
            message: message.into(),
            item: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn plugin(id: &str) -> Source {
        Source::Plugin { id: id.into() }
    }

    #[test]
    fn a_source_is_labelled_for_the_page_and_keyed_for_ids() {
        for (source, label, key) in [
            (Source::Managed, "Managed", "managed"),
            (Source::Synced, "Synced", "synced"),
            (Source::User, "User", "user"),
            (Source::Project, "Project", "project"),
            (Source::ProjectLocal, "Project (Only You)", "project-local"),
            (Source::Memory, "Memory", "memory"),
            (
                plugin("review-kit@example-tools"),
                "review-kit",
                "plugin:review-kit@example-tools",
            ),
            (plugin("solo"), "solo", "plugin:solo"),
            (Source::Connectors, "Connectors", "connectors"),
        ] {
            assert_eq!(source.label(), label, "{source:?}");
            assert_eq!(source.key(), key, "{source:?}");
        }
    }

    #[test]
    fn the_app_never_writes_managed_synced_plugin_or_connector_items() {
        for (source, read_only) in [
            (Source::Managed, true),
            (Source::Synced, true),
            (plugin("review-kit@example-tools"), true),
            (Source::Connectors, true),
            (Source::User, false),
            (Source::Project, false),
            (Source::ProjectLocal, false),
            (Source::Memory, false),
        ] {
            assert_eq!(source.read_only(), read_only, "{source:?}");
        }
    }

    #[test]
    fn sources_and_types_serialize_the_way_the_page_reads_them() {
        assert_eq!(
            serde_json::to_value(Source::ProjectLocal).unwrap(),
            json!({ "kind": "projectLocal" })
        );
        assert_eq!(
            serde_json::to_value(plugin("review-kit@example-tools")).unwrap(),
            json!({ "kind": "plugin", "id": "review-kit@example-tools" })
        );
        for (item_type, expected) in [
            (ItemType::ClaudeMd, "claudeMd"),
            (ItemType::McpServer, "mcpServer"),
            (ItemType::OutputStyle, "outputStyle"),
            (ItemType::MemoryNote, "memoryNote"),
            (ItemType::Skill, "skill"),
        ] {
            assert_eq!(
                serde_json::to_value(item_type).unwrap(),
                json!(expected),
                "{item_type:?}"
            );
        }
    }

    #[test]
    fn a_new_item_is_identified_by_source_type_and_key_and_otherwise_empty() {
        let item = Item::new(
            Source::Managed,
            ItemType::McpServer,
            "audit",
            "audit".into(),
            "Audit".into(),
        );

        assert_eq!(item.id, "managed/mcp-server/audit");
        assert!(item.read_only);
        assert_eq!(
            serde_json::to_value(&item).unwrap(),
            json!({
                "id": "managed/mcp-server/audit",
                "type": "mcpServer",
                "source": { "kind": "managed" },
                "name": "Audit",
                "slug": "audit",
                "path": null,
                "extraFiles": [],
                "description": "",
                "fields": [],
                "body": "",
                "config": null,
                "imports": [],
                "paths": [],
                "readOnly": true,
                "notice": null,
                "origin": null,
                "modified": null,
            })
        );
    }

    #[test]
    fn a_file_item_is_keyed_by_its_path() {
        let item = Item::for_file(
            Source::User,
            ItemType::Skill,
            Path::new("/w/home/.claude/skills/demo/SKILL.md"),
            "demo".into(),
            "Demo".into(),
        );

        assert_eq!(item.id, "user/skill//w/home/.claude/skills/demo/SKILL.md");
        assert_eq!(
            item.path,
            Some(PathBuf::from("/w/home/.claude/skills/demo/SKILL.md"))
        );
        assert!(!item.read_only);
    }

    #[test]
    fn a_field_is_found_by_its_key() {
        let mut item = Item::new(
            Source::User,
            ItemType::Skill,
            "k",
            "demo".into(),
            "Demo".into(),
        );
        item.fields.push(Field {
            key: "model".into(),
            value: json!("sonnet"),
        });

        assert_eq!(item.field("model"), Some(&json!("sonnet")));
        assert_eq!(item.field("missing"), None);
    }
}
