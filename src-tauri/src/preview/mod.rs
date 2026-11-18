//! The session preview: the blocks a new session starts with, in the order Claude Code assembles them, each with
//! its text and cost; and layers (one per source or plugin) the owner can switch off, or for a plugin that is turned
//! off, on, to see what the session would cost. Switching writes nothing: the scan is resolved again without the
//! layer's items, or with the plugin enabled, so a same-named item of another source can win instead. Pure: `build`
//! takes the scan and what resolving needs; `switches` holds what is switched, `commands` the commands.

mod blocks;
pub mod commands;
mod switches;
mod text;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, WindowShare};
use crate::environment::{Environment, ItemState, ResolveContext, resolve};
use crate::list::{Icon, source_icon};
use crate::scan::{Scan, Source};

pub use blocks::{PreviewBlock, PreviewLine, blocks};
pub use switches::{PreviewState, PreviewSwitches};
pub use text::PreviewSegment;

const LEAD: &str = "What a new session starts with, in order. Switch sources off, or turn on a plugin that is off, to \
                    see what a session would start with; nothing is changed on disk.";

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionPreview {
    /// What the page is and how to use it.
    pub lead: String,
    /// What a new session starts with, in order, as the layers are switched.
    pub blocks: Vec<PreviewBlock>,
    /// Every source with an item that loads, and every plugin that is turned off, in source order; the order never
    /// follows the switches.
    pub layers: Vec<PreviewLayer>,
    /// The preview's every-session tokens.
    pub tokens: u32,
    /// `≈ 12k`.
    pub total: String,
    /// The environment's every-session tokens as it is.
    pub actual_tokens: u32,
    /// `≈ 18k → 12k` while a layer is switched.
    pub change: Option<String>,
    /// `−6k`, `+2k` while a layer is switched.
    pub delta: Option<String>,
    pub windows: Vec<WindowShare>,
    /// The preview's share of the primary window: `2.1% of context`.
    pub context: String,
    /// The preview's total is above the warning threshold.
    pub warning: bool,
}

/// A source the preview can leave out, or a plugin that is turned off the preview can turn on.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PreviewLayer {
    /// The source key (`user`, `plugin:review-kit@example-tools`), as `preview:include:<key>` names it.
    pub key: String,
    pub label: String,
    pub icon: Icon,
    /// What its items add to every session when it is on: `2.4k`.
    pub amount: String,
    /// In the preview.
    pub on: bool,
    /// A plugin that is turned off in the environment; on only while the preview turns it on.
    pub turned_off: bool,
    /// Differs from how the environment has it: a source left out, or a plugin that is off turned on.
    pub switched: bool,
    /// What a click does.
    pub hint: String,
}

/// The preview of `scan` with `switches` applied; `home` shortens paths.
pub fn build(
    scan: &Scan,
    context: &ResolveContext,
    switches: &PreviewSwitches,
    home: &Path,
) -> SessionPreview {
    let full = resolve(scan, context);
    let layers = layers(&full, switches);
    let off = switched(&layers, false);
    let on = switched(&layers, true);
    let changed = !off.is_empty() || !on.is_empty();
    let partial = changed.then(|| resolve(&adjusted(scan, &off, &on), context));
    let shown = partial.as_ref().unwrap_or(&full);
    let actual = full.totals.every_session;
    let tokens = shown.totals.every_session;
    SessionPreview {
        lead: LEAD.into(),
        blocks: blocks(shown, scan, home),
        layers,
        tokens,
        total: shown.totals.label.clone(),
        actual_tokens: actual,
        change: changed.then(|| {
            format!(
                "{} → {}",
                cost::format_tokens(actual),
                cost::compact(tokens)
            )
        }),
        delta: changed.then(|| delta(actual, tokens)),
        windows: shown.totals.windows.clone(),
        context: shown.totals.context.clone(),
        warning: shown.totals.warning,
    }
}

/// `−6k`, `+120`, `±0`.
fn delta(from: u32, to: u32) -> String {
    match to.cmp(&from) {
        std::cmp::Ordering::Less => format!("−{}", cost::compact(from - to)),
        std::cmp::Ordering::Greater => format!("+{}", cost::compact(to - from)),
        std::cmp::Ordering::Equal => "±0".into(),
    }
}

/// The keys of the layers switched away from how the environment has them: sources left out (`turned_off` false)
/// or plugins turned on (`turned_off` true).
fn switched(layers: &[PreviewLayer], turned_off: bool) -> Vec<String> {
    layers
        .iter()
        .filter(|layer| layer.switched && layer.turned_off == turned_off)
        .map(|layer| layer.key.clone())
        .collect()
}

/// One layer per source with an active item or a plugin that is turned off, in source order.
pub fn layers(environment: &Environment, switches: &PreviewSwitches) -> Vec<PreviewLayer> {
    let counts =
        |state: ItemState| state == ItemState::Active || state == ItemState::PluginDisabled;
    let mut sources: Vec<&Source> = Vec::new();
    for item in environment.items.iter().filter(|item| counts(item.state)) {
        if !sources.contains(&&item.source) {
            sources.push(&item.source);
        }
    }
    sources
        .into_iter()
        .map(|source| {
            let key = source.key();
            let of_source = || {
                environment
                    .items
                    .iter()
                    .filter(|item| item.source == *source)
            };
            let turned_off = !of_source().any(|item| item.state == ItemState::Active);
            let loaded = if turned_off {
                ItemState::PluginDisabled
            } else {
                ItemState::Active
            };
            let tokens: u32 = of_source()
                .filter(|item| item.state == loaded)
                .map(|item| item.cost.every_session)
                .sum();
            let on = if turned_off {
                switches.on.contains(&key)
            } else {
                !switches.off.contains(&key)
            };
            let label = source.label();
            PreviewLayer {
                hint: hint(&label, on, turned_off),
                key,
                label,
                icon: source_icon(source),
                amount: cost::compact(tokens),
                switched: on == turned_off,
                on,
                turned_off,
            }
        })
        .collect()
}

fn hint(label: &str, on: bool, turned_off: bool) -> String {
    match (turned_off, on) {
        (false, true) => format!("Preview the session without {label}"),
        (false, false) => format!("Put {label} back into the preview"),
        (true, false) => format!("{label} is turned off; preview the session with it"),
        (true, true) => format!("Leave {label} out again, as it is turned off"),
    }
}

/// The scan without the items of the sources keyed in `off`, with the plugins keyed in `on` enabled.
fn adjusted(scan: &Scan, off: &[String], on: &[String]) -> Scan {
    Scan {
        items: scan
            .items
            .iter()
            .filter(|item| !off.contains(&item.source.key()))
            .cloned()
            .collect(),
        problems: scan.problems.clone(),
        connectors_pending: scan.connectors_pending,
        plugins: scan
            .plugins
            .iter()
            .map(|plugin| {
                let mut plugin = plugin.clone();
                let key = Source::Plugin {
                    id: plugin.id.clone(),
                }
                .key();
                plugin.enabled |= on.contains(&key);
                plugin
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::Category;
    use crate::environment::ProfileInfo;
    use crate::list::Places;
    use crate::overview::Link;
    use crate::scan::{Field, Import, ImportState, Item, ItemType};
    use crate::sessions::Observed;

    const HOME: &str = "/w/home";
    const CORE: u32 = 100;
    const CLAUDE_MD: &str = "user/claude-md/CLAUDE.md";
    const CORE_NOTE: &str =
        "Claude Code’s system prompt and built-in tools; its size is set in Settings";

    fn context(core: u32) -> ResolveContext {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        ResolveContext {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            budget: core.into(),
            observed: None,
            project_state: None,
        }
    }

    fn prose(tokens: usize) -> String {
        "x".repeat(tokens * 18 / 5)
    }

    fn item(source: Source, item_type: ItemType, slug: &str, name: &str) -> Item {
        Item::new(source, item_type, slug, slug.into(), name.into())
    }

    fn with_body(item: Item, tokens: usize) -> Item {
        Item {
            body: prose(tokens),
            ..item
        }
    }

    fn with_description(item: Item, description: &str) -> Item {
        Item {
            description: description.into(),
            ..item
        }
    }

    fn at(item: Item, path: &str) -> Item {
        Item {
            path: Some(PathBuf::from(path)),
            ..item
        }
    }

    fn scan_of(items: Vec<Item>) -> Scan {
        Scan {
            items,
            problems: Vec::new(),
            connectors_pending: false,
            plugins: Vec::new(),
        }
    }

    fn claude_md(tokens: usize) -> Item {
        with_body(
            at(
                item(Source::User, ItemType::ClaudeMd, "CLAUDE.md", "CLAUDE.md"),
                "/w/home/.claude/CLAUDE.md",
            ),
            tokens,
        )
    }

    fn rule(source: Source, slug: &str, tokens: usize) -> Item {
        with_body(item(source, ItemType::Rule, slug, slug), tokens)
    }

    fn switched_off(off: &[&str]) -> PreviewSwitches {
        PreviewSwitches {
            off: off.iter().map(|key| key.to_string()).collect(),
            on: Vec::new(),
        }
    }

    fn preview(scan: &Scan, off: &[&str]) -> SessionPreview {
        build(scan, &context(CORE), &switched_off(off), Path::new(HOME))
    }

    fn block_keys(preview: &SessionPreview) -> Vec<&str> {
        preview
            .blocks
            .iter()
            .map(|block| block.key.as_str())
            .collect()
    }

    fn layer_states(preview: &SessionPreview) -> Vec<(&str, &str, bool)> {
        preview
            .layers
            .iter()
            .map(|layer| (layer.key.as_str(), layer.amount.as_str(), layer.on))
            .collect()
    }

    fn user_and_project() -> Scan {
        scan_of(vec![claude_md(20), rule(Source::Project, "api", 10)])
    }

    fn session_hook(source: Source, event: &str, description: &str) -> Item {
        with_description(item(source, ItemType::Hook, event, event), description)
    }

    fn session_start_block(lines: Vec<PreviewLine>, hook_outputs: &[&str]) -> PreviewBlock {
        let mut text: Vec<String> = hook_outputs
            .iter()
            .map(|description| format!("SessionStart hook output: {description}"))
            .collect();
        text.extend([
            "The environment: working folder, git status, platform, shell and OS version"
                .to_string(),
            "The model and today's date".to_string(),
            "The instructions of the MCP servers that connect".to_string(),
        ]);
        PreviewBlock {
            key: "session-start".into(),
            title: "Added at session start".into(),
            subtitle: "Known only when the session starts; the preview runs nothing".into(),
            category: Category::Core,
            tokens: 0,
            amount: "Varies".into(),
            link: None,
            lines,
            content: vec![PreviewSegment::Text {
                text: text.join("\n"),
            }],
            note: None,
        }
    }

    fn session_start_of(preview: &SessionPreview) -> &PreviewBlock {
        preview.blocks.last().expect("every preview has blocks")
    }

    /// The blocks between the core and the session-start block.
    fn middle(preview: &SessionPreview) -> &[PreviewBlock] {
        &preview.blocks[1..preview.blocks.len() - 1]
    }

    #[test]
    fn a_session_starts_with_the_core_and_what_the_start_adds_when_nothing_loads() {
        let preview = preview(&scan_of(Vec::new()), &[]);

        assert_eq!(
            preview.blocks,
            vec![
                PreviewBlock {
                    key: "core".into(),
                    title: "Claude Code core".into(),
                    subtitle: CORE_NOTE.into(),
                    category: Category::Core,
                    tokens: CORE,
                    amount: "≈ 100".into(),
                    link: None,
                    lines: Vec::new(),
                    content: Vec::new(),
                    note: None,
                },
                session_start_block(Vec::new(), &[]),
            ]
        );
        assert_eq!(preview.layers, Vec::new());
        assert_eq!((preview.tokens, preview.actual_tokens), (100, 100));
        assert_eq!(preview.total, "≈ 100");
    }

    #[test]
    fn blocks_follow_the_order_claude_code_assembles_them() {
        let command = Item {
            fields: vec![Field {
                key: "description".into(),
                value: json!("Daily"),
            }],
            ..with_description(
                item(Source::User, ItemType::Command, "standup", "Standup"),
                "Daily",
            )
        };
        let scan = scan_of(vec![
            Item {
                config: Some(json!({ "outputStyle": "concise" })),
                ..item(
                    Source::User,
                    ItemType::Settings,
                    "settings.json",
                    "settings.json",
                )
            },
            with_body(
                item(Source::User, ItemType::OutputStyle, "concise", "Concise"),
                10,
            ),
            with_description(
                item(Source::User, ItemType::McpServer, "db", "db"),
                "node tools/db.js",
            ),
            with_description(
                item(Source::User, ItemType::Agent, "reviewer", "Reviewer"),
                "Reviews code",
            ),
            with_description(
                item(Source::User, ItemType::Skill, "release", "Release"),
                "Drafts notes",
            ),
            command,
            with_body(
                item(
                    Source::Memory,
                    ItemType::MemoryNote,
                    "MEMORY.md",
                    "Memory index",
                ),
                10,
            ),
            rule(Source::User, "style", 10),
            Item {
                paths: vec!["*.ts".into()],
                ..rule(Source::User, "typescript", 10)
            },
            claude_md(20),
        ]);

        let preview = preview(&scan, &[]);

        assert_eq!(
            preview
                .blocks
                .iter()
                .map(|block| (block.key.as_str(), block.category))
                .collect::<Vec<_>>(),
            [
                ("core", Category::Core),
                ("user/output-style/concise", Category::OutputStyle),
                ("mcp", Category::Mcp),
                ("agents", Category::Agents),
                ("skills", Category::Skills),
                (CLAUDE_MD, Category::ContextFiles),
                ("user/rule/style", Category::ContextFiles),
                ("memory/memory/MEMORY.md", Category::Memory),
                ("session-start", Category::Core),
            ]
        );
    }

    #[test]
    fn the_session_start_block_lists_the_active_session_start_hooks_with_their_output() {
        let scan = scan_of(vec![
            session_hook(Source::User, "SessionStart", "Print the branch"),
            session_hook(Source::Project, "SessionStart", "List open tasks"),
            session_hook(Source::User, "Stop", "Play a sound"),
        ]);

        let preview = preview(&scan, &[]);

        let block = session_start_of(&preview);
        assert_eq!(
            block.content,
            session_start_block(Vec::new(), &["Print the branch", "List open tasks"]).content
        );
        assert_eq!(
            block
                .lines
                .iter()
                .map(|line| (line.link.label.as_str(), line.amount.as_str(), line.depth))
                .collect::<Vec<_>>(),
            [("SessionStart", "Varies", 0), ("SessionStart", "Varies", 0)]
        );
        assert_eq!(
            (block.tokens, block.amount.as_str(), block.category),
            (0, "Varies", Category::Core)
        );
    }

    #[test]
    fn a_session_start_hook_of_a_turned_off_plugin_is_not_listed() {
        let plugin = Source::Plugin {
            id: REVIEW_KIT.into(),
        };
        let mut scan = scan_with_plugin_off();
        scan.items = vec![session_hook(plugin, "SessionStart", "Print the branch")];

        let preview = with_switches(&scan, &[], &[]);

        assert_eq!(
            session_start_of(&preview),
            &session_start_block(Vec::new(), &[])
        );
    }

    #[test]
    fn a_session_start_hook_of_a_layer_switched_off_is_not_listed() {
        let scan = scan_of(vec![
            session_hook(Source::User, "SessionStart", "Print the branch"),
            session_hook(Source::Project, "SessionStart", "List open tasks"),
        ]);

        let preview = preview(&scan, &["project"]);

        assert_eq!(
            session_start_of(&preview).content,
            session_start_block(Vec::new(), &["Print the branch"]).content
        );
        assert_eq!(session_start_of(&preview).lines.len(), 1);
    }

    #[test]
    fn the_session_start_block_costs_nothing_in_the_totals() {
        let without = preview(&user_and_project(), &[]);
        let with_hook = {
            let mut items = user_and_project().items;
            items.push(session_hook(
                Source::User,
                "SessionStart",
                "Print the branch",
            ));
            preview(&scan_of(items), &[])
        };

        assert_eq!(with_hook.tokens, without.tokens);
        assert_eq!(with_hook.total, without.total);
    }

    #[test]
    fn a_file_block_names_its_source_and_path_and_links_to_its_item() {
        let scan = scan_of(vec![claude_md(20), rule(Source::User, "style", 10)]);

        let preview = preview(&scan, &[]);

        assert_eq!(
            preview.blocks[1],
            PreviewBlock {
                key: CLAUDE_MD.into(),
                title: "CLAUDE.md".into(),
                subtitle: "User · ~/.claude/CLAUDE.md".into(),
                category: Category::ContextFiles,
                tokens: 20,
                amount: "≈ 20".into(),
                link: Some(Link {
                    label: "CLAUDE.md".into(),
                    detail: "User".into(),
                    places: Places {
                        sources: Some("user".into()),
                        types: Some("claude-md".into()),
                        files: Some("user".into()),
                        item: Some(CLAUDE_MD.into()),
                        file: Some("file:/w/home/.claude/CLAUDE.md".into()),
                    },
                }),
                lines: Vec::new(),
                content: vec![PreviewSegment::Text { text: prose(20) }],
                note: None,
            }
        );
        assert_eq!(preview.blocks[2].subtitle, "User");
    }

    #[test]
    fn a_files_loaded_imports_are_its_lines_with_their_depth() {
        let import =
            |reference: &str, state: ImportState, tokens: usize, imports: Vec<Import>| Import {
                reference: reference.into(),
                path: PathBuf::from("/w/home/.claude").join(reference),
                state,
                text: if state == ImportState::Loaded {
                    prose(tokens)
                } else {
                    String::new()
                },
                imports,
            };
        let claude_md = Item {
            imports: vec![
                import(
                    "docs/a.md",
                    ImportState::Loaded,
                    20,
                    vec![
                        import("docs/c.md", ImportState::Loaded, 10, Vec::new()),
                        import("docs/d.md", ImportState::Missing, 0, Vec::new()),
                    ],
                ),
                import("docs/b.md", ImportState::Missing, 0, Vec::new()),
                import("docs/e.md", ImportState::Loaded, 5, Vec::new()),
            ],
            ..claude_md(20)
        };

        let preview = preview(&scan_of(vec![claude_md]), &[]);

        let block = &preview.blocks[1];
        assert_eq!((block.tokens, block.amount.as_str()), (55, "≈ 55"));
        let row_a = format!("import:{CLAUDE_MD}:/w/home/.claude/docs/a.md");
        let places = |item: String, file: &str| Places {
            sources: Some("user".into()),
            types: Some("claude-md".into()),
            files: Some("user".into()),
            item: Some(item),
            file: Some(format!("file:/w/home/.claude/{file}")),
        };
        assert_eq!(
            block.lines,
            vec![
                PreviewLine {
                    link: Link {
                        label: "docs/a.md".into(),
                        detail: String::new(),
                        places: places(row_a.clone(), "docs/a.md"),
                    },
                    amount: "20".into(),
                    depth: 0,
                },
                PreviewLine {
                    link: Link {
                        label: "docs/c.md".into(),
                        detail: String::new(),
                        places: places(
                            format!("import:{row_a}:/w/home/.claude/docs/c.md"),
                            "docs/c.md"
                        ),
                    },
                    amount: "10".into(),
                    depth: 1,
                },
                PreviewLine {
                    link: Link {
                        label: "docs/e.md".into(),
                        detail: String::new(),
                        places: places(
                            format!("import:{CLAUDE_MD}:/w/home/.claude/docs/e.md"),
                            "docs/e.md"
                        ),
                    },
                    amount: "5".into(),
                    depth: 0,
                },
            ]
        );
    }

    #[test]
    fn the_listings_hold_one_line_per_item_with_the_sum_of_their_costs() {
        let command = Item {
            fields: vec![Field {
                key: "description".into(),
                value: json!("Daily"),
            }],
            ..with_description(
                item(Source::User, ItemType::Command, "standup", "Standup"),
                "Daily",
            )
        };
        let scan = scan_of(vec![
            with_description(
                item(Source::User, ItemType::Skill, "release", "Release"),
                "Drafts notes",
            ),
            command,
            with_description(
                item(Source::User, ItemType::Agent, "reviewer", "Reviewer"),
                "Reviews code",
            ),
            with_description(
                item(Source::User, ItemType::McpServer, "db", "db"),
                "node tools/db.js",
            ),
        ]);

        let preview = preview(&scan, &[]);

        let listings: Vec<(&str, &str, u32, &str, Vec<(&str, &str, u32)>)> = middle(&preview)
            .iter()
            .map(|block| {
                (
                    block.key.as_str(),
                    block.title.as_str(),
                    block.tokens,
                    block.amount.as_str(),
                    block
                        .lines
                        .iter()
                        .map(|line| (line.link.label.as_str(), line.amount.as_str(), line.depth))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            listings,
            [
                ("mcp", "MCP tools (1)", 7, "≈ 7", vec![("db", "7", 0)]),
                ("agents", "Agents (1)", 7, "≈ 7", vec![("Reviewer", "7", 0)]),
                (
                    "skills",
                    "Skills (2)",
                    11,
                    "≈ 11",
                    vec![("Release", "6", 0), ("Standup", "5", 0)]
                ),
            ]
        );
        assert!(middle(&preview).iter().all(|block| block.link.is_none()));
        assert_eq!(
            middle(&preview)
                .iter()
                .map(|block| block.subtitle.as_str())
                .collect::<Vec<_>>(),
            [
                "Tool names of the servers; a tool's full definition loads when Claude looks it up",
                "Listed in the Agent tool beside Claude Code's own; the prompt loads when Claude hands work over",
                "Listed in the Skill tool beside Claude Code's own; the instructions load when used",
            ]
        );
    }

    #[test]
    fn blocks_that_would_be_empty_are_left_out() {
        let when_used_only = Item {
            paths: vec!["*.ts".into()],
            ..rule(Source::User, "typescript", 10)
        };
        for (items, expected) in [
            (vec![when_used_only], vec!["core", "session-start"]),
            (
                vec![claude_md(20)],
                vec!["core", CLAUDE_MD, "session-start"],
            ),
        ] {
            let preview = preview(&scan_of(items), &[]);

            assert_eq!(block_keys(&preview), expected);
        }
    }

    #[test]
    fn a_layer_is_a_source_with_an_item_that_loads_in_source_order_with_its_cost() {
        let plugin = Source::Plugin {
            id: "review-kit@example-tools".into(),
        };
        let scan = scan_of(vec![
            claude_md(20),
            rule(Source::Project, "api", 10),
            rule(plugin, "checks", 5),
        ]);

        let preview = preview(&scan, &[]);

        assert_eq!(
            preview.layers,
            vec![
                PreviewLayer {
                    key: "user".into(),
                    label: "User".into(),
                    icon: Icon::User,
                    amount: "20".into(),
                    on: true,
                    turned_off: false,
                    switched: false,
                    hint: "Preview the session without User".into(),
                },
                PreviewLayer {
                    key: "project".into(),
                    label: "Project".into(),
                    icon: Icon::Project,
                    amount: "10".into(),
                    on: true,
                    turned_off: false,
                    switched: false,
                    hint: "Preview the session without Project".into(),
                },
                PreviewLayer {
                    key: "plugin:review-kit@example-tools".into(),
                    label: "review-kit".into(),
                    icon: Icon::Plugin,
                    amount: "5".into(),
                    on: true,
                    turned_off: false,
                    switched: false,
                    hint: "Preview the session without review-kit".into(),
                },
            ]
        );
        assert_eq!(
            (preview.change.as_deref(), preview.delta.as_deref()),
            (None, None)
        );
    }

    #[test]
    fn a_source_whose_items_do_not_load_is_no_layer() {
        let waiting = with_description(
            item(Source::Project, ItemType::McpServer, "db", "db"),
            "node tools/db.js",
        );

        let preview = preview(&scan_of(vec![waiting]), &[]);

        assert_eq!(preview.layers, Vec::new());
        assert_eq!(block_keys(&preview), ["core", "session-start"]);
    }

    #[test]
    fn switching_a_layer_off_drops_its_blocks_and_tokens_and_reports_the_change() {
        let preview = preview(&user_and_project(), &["project"]);

        assert_eq!(block_keys(&preview), ["core", CLAUDE_MD, "session-start"]);
        assert_eq!(
            (
                preview.tokens,
                preview.actual_tokens,
                preview.total.as_str()
            ),
            (120, 130, "≈ 120")
        );
        assert_eq!(preview.change.as_deref(), Some("≈ 130 → 120"));
        assert_eq!(preview.delta.as_deref(), Some("−10"));
        assert_eq!(
            layer_states(&preview),
            [("user", "20", true), ("project", "10", false)]
        );
        assert_eq!(
            preview
                .windows
                .iter()
                .map(|window| window.percent.as_str())
                .collect::<Vec<_>>(),
            ["<1%"]
        );
    }

    #[test]
    fn the_core_block_carries_the_measured_core_and_its_note_when_a_session_measured_it() {
        let mut context = context(CORE);
        context.observed = Some(Observed {
            model: "claude-opus-5-5".into(),
            large_window: false,
            start_tokens: None,
            started: Some("2026-11-10T12:00:00Z".into()),
            core_tokens: Some(14_000),
        });
        let scan = user_and_project();

        let preview = build(
            &scan,
            &context,
            &switched_off(&["project"]),
            Path::new(HOME),
        );

        assert_eq!(preview.blocks[0].tokens, 14_000);
        assert_eq!(
            preview.blocks[0].subtitle,
            "Claude Code’s system prompt, tools and what it adds to every session: ≈ 14k as your latest session on \
             Nov 10 measured it"
        );
        assert_eq!((preview.tokens, preview.actual_tokens), (14_020, 14_030));
    }

    #[test]
    fn with_every_layer_on_the_preview_is_the_environment_without_a_change() {
        let preview = preview(&user_and_project(), &[]);

        assert_eq!(
            (
                preview.tokens,
                preview.actual_tokens,
                preview.total.as_str()
            ),
            (130, 130, "≈ 130")
        );
        assert_eq!(
            (preview.change.as_deref(), preview.delta.as_deref()),
            (None, None)
        );
        assert_eq!(
            block_keys(&preview),
            ["core", CLAUDE_MD, "project/rule/api", "session-start"]
        );
    }

    #[test]
    fn switching_every_layer_off_leaves_the_core() {
        let preview = preview(&user_and_project(), &["user", "project"]);

        assert_eq!(block_keys(&preview), ["core", "session-start"]);
        assert_eq!(preview.tokens, 100);
        assert_eq!(preview.change.as_deref(), Some("≈ 130 → 100"));
        assert_eq!(preview.delta.as_deref(), Some("−30"));
        assert_eq!(
            layer_states(&preview),
            [("user", "20", false), ("project", "10", false)]
        );
    }

    #[test]
    fn keys_that_are_no_layer_change_nothing() {
        let scan = user_and_project();

        for off in [vec!["nope"], vec!["", "plugin:gone@example-tools"]] {
            let preview = preview(&scan, &off);

            assert_eq!(
                (preview.change.clone(), preview.delta.clone()),
                (None, None),
                "{off:?}"
            );
            assert_eq!(preview.tokens, 130, "{off:?}");
            assert!(preview.layers.iter().all(|layer| layer.on), "{off:?}");
        }
    }

    #[test]
    fn turning_off_a_winner_lets_the_item_it_shadowed_load() {
        let skill = |source: Source, description: &str| {
            with_description(
                item(source, ItemType::Skill, "release", "Release"),
                description,
            )
        };
        let scan = scan_of(vec![
            skill(Source::Project, &"p".repeat(25)),
            skill(Source::User, "a"),
        ]);

        let preview = preview(&scan, &["user"]);

        assert_eq!(block_keys(&preview), ["core", "skills", "session-start"]);
        assert_eq!(preview.blocks[1].lines[0].link.detail, "Project");
        assert_eq!((preview.tokens, preview.actual_tokens), (110, 103));
        assert_eq!(preview.change.as_deref(), Some("≈ 103 → 110"));
        assert_eq!(preview.delta.as_deref(), Some("+7"));
        assert_eq!(layer_states(&preview), [("user", "3", false)]);
    }

    #[test]
    fn a_layer_that_adds_nothing_changes_nothing_when_switched_off() {
        let scan = scan_of(vec![
            claude_md(10),
            Item {
                config: Some(json!({})),
                ..item(
                    Source::Project,
                    ItemType::Settings,
                    "settings.json",
                    "settings.json",
                )
            },
        ]);

        let preview = preview(&scan, &["project"]);

        assert_eq!(preview.change.as_deref(), Some("≈ 110 → 110"));
        assert_eq!(preview.delta.as_deref(), Some("±0"));
        assert_eq!(
            layer_states(&preview),
            [("user", "10", true), ("project", "0", false)]
        );
    }

    #[test]
    fn the_warning_follows_the_preview_not_the_environment() {
        let scan = scan_of(vec![
            claude_md(10_000),
            rule(Source::Project, "api", 30_000),
        ]);
        let mut context = context(70_000);
        context.budget.warn_above = 100_000;
        let build_off = |off: &[&str]| build(&scan, &context, &switched_off(off), Path::new(HOME));

        let full = build_off(&[]);
        let trimmed = build_off(&["project"]);

        assert_eq!((full.warning, full.total.as_str()), (true, "≈ 110k"));
        assert_eq!((trimmed.warning, trimmed.total.as_str()), (false, "≈ 80k"));
        assert_eq!(trimmed.change.as_deref(), Some("≈ 110k → 80k"));
        assert_eq!(trimmed.delta.as_deref(), Some("−30k"));
    }

    #[test]
    fn the_context_share_follows_the_shown_totals_with_layers_off() {
        let scan = scan_of(vec![
            claude_md(10_000),
            rule(Source::Project, "api", 30_000),
        ]);
        let context = context(70_000);
        let build_off = |off: &[&str]| build(&scan, &context, &switched_off(off), Path::new(HOME));

        let full = build_off(&[]);
        let trimmed = build_off(&["project"]);

        assert_eq!(full.context, "55% of context");
        assert_eq!(trimmed.context, "40% of context");
    }

    #[test]
    fn a_preview_serializes_with_the_names_the_page_reads() {
        let value = serde_json::to_value(preview(&user_and_project(), &["project"])).unwrap();

        let mut keys: Vec<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "actualTokens",
                "blocks",
                "change",
                "context",
                "delta",
                "layers",
                "lead",
                "tokens",
                "total",
                "warning",
                "windows"
            ]
        );
        assert_eq!(
            value["blocks"][0],
            json!({
                "key": "core",
                "title": "Claude Code core",
                "subtitle": CORE_NOTE,
                "category": "core",
                "tokens": 100,
                "amount": "≈ 100",
                "link": null,
                "lines": [],
                "content": [],
                "note": null,
            })
        );
        assert_eq!(
            value["layers"][1],
            json!({
                "key": "project",
                "label": "Project",
                "icon": "project",
                "amount": "10",
                "on": false,
                "turnedOff": false,
                "switched": true,
                "hint": "Put Project back into the preview",
            })
        );
    }

    #[test]
    fn a_files_text_is_its_body_trimmed() {
        let note = Item {
            body: "\n  Use tabs.\n\n".into(),
            ..claude_md(0)
        };

        let preview = preview(&scan_of(vec![note]), &[]);

        assert_eq!(
            preview.blocks[1].content,
            vec![PreviewSegment::Text {
                text: "Use tabs.".into()
            }]
        );
        assert_eq!(preview.blocks[1].note, None);
    }

    #[test]
    fn a_files_loaded_imports_stand_in_its_text_where_they_are_referenced() {
        let note = Item {
            body: "Style: @docs/a.md\nDone".into(),
            imports: vec![
                Import {
                    reference: "docs/a.md".into(),
                    path: PathBuf::from("/w/home/.claude/docs/a.md"),
                    state: ImportState::Loaded,
                    text: prose(5),
                    imports: Vec::new(),
                },
                Import {
                    reference: "docs/b.md".into(),
                    path: PathBuf::from("/w/home/.claude/docs/b.md"),
                    state: ImportState::Missing,
                    text: String::new(),
                    imports: Vec::new(),
                },
            ],
            ..claude_md(0)
        };

        let preview = preview(&scan_of(vec![note]), &[]);

        assert_eq!(
            preview.blocks[1].content,
            vec![
                PreviewSegment::Text {
                    text: "Style: ".into()
                },
                PreviewSegment::Imported {
                    reference: "@docs/a.md".into(),
                    path: "~/.claude/docs/a.md".into(),
                    amount: "5".into(),
                    link: Link {
                        label: "docs/a.md".into(),
                        detail: String::new(),
                        places: Places {
                            sources: Some("user".into()),
                            types: Some("claude-md".into()),
                            files: Some("user".into()),
                            item: Some(format!("import:{CLAUDE_MD}:/w/home/.claude/docs/a.md")),
                            file: Some("file:/w/home/.claude/docs/a.md".into()),
                        },
                    },
                    content: vec![PreviewSegment::Text { text: prose(5) }],
                },
                PreviewSegment::Text {
                    text: "Done".into()
                },
            ]
        );
    }

    #[test]
    fn the_memory_index_is_cut_after_200_lines_with_a_note_on_what_is_left_out() {
        let index = |lines: usize| {
            let body: Vec<String> = (1..=lines).map(|n| format!("- note {n}")).collect();
            Item {
                body: body.join("\n"),
                ..item(
                    Source::Memory,
                    ItemType::MemoryNote,
                    "MEMORY.md",
                    "Memory index",
                )
            }
        };
        let kept = |lines: usize| {
            (1..=lines)
                .map(|n| format!("- note {n}"))
                .collect::<Vec<_>>()
                .join("\n")
        };

        for (lines, shown, note) in [
            (5, 5, None),
            (200, 200, None),
            (
                201,
                200,
                Some("Only the first 200 lines (at most 25 KB) load; 1 more are left out."),
            ),
            (
                230,
                200,
                Some("Only the first 200 lines (at most 25 KB) load; 30 more are left out."),
            ),
        ] {
            let preview = preview(&scan_of(vec![index(lines)]), &[]);

            let block = &preview.blocks[1];
            assert_eq!(block.key, "memory/memory/MEMORY.md", "{lines}");
            assert_eq!(
                block.content,
                vec![PreviewSegment::Text { text: kept(shown) }],
                "{lines}"
            );
            assert_eq!(block.note.as_deref(), note, "{lines}");
        }
    }

    #[test]
    fn the_memory_index_is_also_cut_at_25_kb_at_a_line_end() {
        let line = format!("- {}", "n".repeat(298));
        let body = vec![line.as_str(); 150].join("\n");
        let index = Item {
            body,
            ..item(
                Source::Memory,
                ItemType::MemoryNote,
                "MEMORY.md",
                "Memory index",
            )
        };

        let preview = preview(&scan_of(vec![index]), &[]);

        let block = &preview.blocks[1];
        let fitting = 25 * 1024 / (line.len() + 1);
        assert_eq!(
            block.content,
            vec![PreviewSegment::Text {
                text: vec![line.as_str(); fitting].join("\n")
            }]
        );
        assert_eq!(
            block.note,
            Some(format!(
                "Only the first 200 lines (at most 25 KB) load; {} more are left out.",
                150 - fitting
            ))
        );
    }

    #[test]
    fn block_comments_are_left_out_of_a_files_text_and_its_cost() {
        let commented = Item {
            body: "<!-- reminder to self -->\nUse tabs.\n".into(),
            ..claude_md(0)
        };
        let plain = Item {
            body: "Use tabs.".into(),
            ..claude_md(0)
        };

        let preview = preview(&scan_of(vec![commented]), &[]);
        let plain_preview = self::preview(&scan_of(vec![plain]), &[]);

        assert_eq!(
            preview.blocks[1].content,
            vec![PreviewSegment::Text {
                text: "Use tabs.".into()
            }]
        );
        assert_eq!(preview.blocks[1].tokens, plain_preview.blocks[1].tokens);
    }

    #[test]
    fn the_skills_listing_gets_a_note_above_one_percent_of_the_window() {
        let skills_with = |count: usize, description: &str| {
            scan_of(
                (0..count)
                    .map(|n| {
                        with_description(
                            item(
                                Source::User,
                                ItemType::Skill,
                                &format!("skill-{n}"),
                                "Skill",
                            ),
                            description,
                        )
                    })
                    .collect(),
            )
        };
        let note = Some(
            "Over 1% of the 200k window: Claude Code shortens the listing, the least used skills first.",
        );

        let small = preview(&skills_with(1, "Drafts notes"), &[]);
        let large = preview(&skills_with(10, &"d".repeat(1_536)), &[]);

        let skills = |preview: &SessionPreview| -> (u32, Option<String>) {
            let block = preview
                .blocks
                .iter()
                .find(|block| block.key == "skills")
                .unwrap();
            (block.tokens, block.note.clone())
        };
        assert_eq!(skills(&small).1, None);
        assert!(skills(&large).0 > 2_000);
        assert_eq!(skills(&large).1.as_deref(), note);
    }

    #[test]
    fn a_skill_description_over_the_listing_limit_is_cut_in_the_listing_but_an_agents_is_not() {
        let long = "d".repeat(2_000);
        let scan = scan_of(vec![
            with_description(
                item(Source::User, ItemType::Skill, "release", "Release"),
                &long,
            ),
            with_description(
                item(Source::User, ItemType::Agent, "reviewer", "Reviewer"),
                &long,
            ),
        ]);

        let preview = preview(&scan, &[]);

        let text_of = |key: &str| match preview
            .blocks
            .iter()
            .find(|block| block.key == key)
            .unwrap()
            .content
            .as_slice()
        {
            [PreviewSegment::Text { text }] => text.clone(),
            other => panic!("{key}: expected one text segment, got {other:?}"),
        };
        assert_eq!(
            text_of("skills"),
            format!("- release: {}", "d".repeat(cost::MAX_LISTED_DESCRIPTION))
        );
        assert_eq!(text_of("agents"), format!("- reviewer: {long}"));
    }

    #[test]
    fn a_long_file_other_than_the_memory_index_is_not_cut() {
        let body: Vec<String> = (1..=250).map(|n| format!("Rule {n}.")).collect();
        let long = Item {
            body: body.join("\n"),
            ..rule(Source::User, "long", 0)
        };

        let preview = preview(&scan_of(vec![long]), &[]);

        assert_eq!(
            preview.blocks[1].content,
            vec![PreviewSegment::Text {
                text: body.join("\n")
            }]
        );
        assert_eq!(preview.blocks[1].note, None);
    }

    #[test]
    fn a_listing_shows_one_line_per_item_as_the_tool_lists_it() {
        let command = Item {
            fields: vec![Field {
                key: "description".into(),
                value: json!("Daily"),
            }],
            ..with_description(
                item(Source::User, ItemType::Command, "standup", "Standup"),
                "Daily",
            )
        };
        let scan = scan_of(vec![
            with_description(
                item(Source::User, ItemType::Skill, "release", "Release"),
                "Drafts notes",
            ),
            command,
            with_description(
                item(Source::User, ItemType::Agent, "reviewer", "Reviewer"),
                "Reviews code",
            ),
            with_description(
                item(Source::User, ItemType::McpServer, "db", "db"),
                "node tools/db.js",
            ),
        ]);

        let preview = preview(&scan, &[]);

        let listings: Vec<(&str, String, Option<&str>)> = middle(&preview)
            .iter()
            .map(|block| {
                let [PreviewSegment::Text { text }] = block.content.as_slice() else {
                    panic!("{}: expected one text segment", block.key);
                };
                (block.key.as_str(), text.clone(), block.note.as_deref())
            })
            .collect();
        assert_eq!(
            listings,
            [
                ("mcp", "- db: node tools/db.js".to_string(), None),
                ("agents", "- reviewer: Reviews code".to_string(), None),
                (
                    "skills",
                    "- release: Drafts notes\n- /standup: Daily".to_string(),
                    None
                ),
            ]
        );
    }

    #[test]
    fn a_listed_item_without_a_description_is_just_its_name() {
        let scan = scan_of(vec![item(Source::User, ItemType::Skill, "audit", "Audit")]);

        let preview = preview(&scan, &[]);

        assert_eq!(
            preview.blocks[1].content,
            vec![PreviewSegment::Text {
                text: "- audit".into()
            }]
        );
    }

    const REVIEW_KIT: &str = "review-kit@example-tools";
    const REVIEW_KIT_KEY: &str = "plugin:review-kit@example-tools";

    fn review_kit_skill() -> Item {
        with_description(
            item(
                Source::Plugin {
                    id: REVIEW_KIT.into(),
                },
                ItemType::Skill,
                "release",
                "Release",
            ),
            &"p".repeat(25),
        )
    }

    fn scan_with_plugin_off() -> Scan {
        let mut scan = scan_of(vec![claude_md(20), review_kit_skill()]);
        scan.plugins.push(crate::scan::PluginInfo {
            id: REVIEW_KIT.into(),
            name: "review-kit".into(),
            root: "/w/home/.claude/plugins/review-kit".into(),
            enabled: false,
            version: None,
            description: None,
            marketplace: "example-tools".into(),
            marketplace_source: None,
            scope: None,
            switches: Vec::new(),
        });
        scan
    }

    fn with_switches(scan: &Scan, off: &[&str], on: &[&str]) -> SessionPreview {
        let keys = |keys: &[&str]| keys.iter().map(|key| key.to_string()).collect();
        let switches = PreviewSwitches {
            off: keys(off),
            on: keys(on),
        };
        build(scan, &context(CORE), &switches, Path::new(HOME))
    }

    fn plugin_layer(preview: &SessionPreview) -> &PreviewLayer {
        preview
            .layers
            .iter()
            .find(|layer| layer.key == REVIEW_KIT_KEY)
            .expect("the plugin that is turned off is a layer")
    }

    #[test]
    fn a_plugin_that_is_turned_off_is_a_layer_that_stays_out_of_the_preview() {
        let scan = scan_with_plugin_off();
        let preview = with_switches(&scan, &[], &[]);
        let turned_on = with_switches(&scan, &[], &[REVIEW_KIT_KEY]);
        let items_cost = turned_on.tokens - preview.tokens;

        assert!(items_cost > 0);
        assert_eq!(
            plugin_layer(&preview),
            &PreviewLayer {
                key: REVIEW_KIT_KEY.into(),
                label: "review-kit".into(),
                icon: Icon::Plugin,
                amount: cost::compact(items_cost),
                on: false,
                turned_off: true,
                switched: false,
                hint: "review-kit is turned off; preview the session with it".into(),
            }
        );
        assert_eq!(block_keys(&preview), ["core", CLAUDE_MD, "session-start"]);
        assert_eq!((preview.tokens, preview.actual_tokens), (120, 120));
        assert_eq!(
            (preview.change.as_deref(), preview.delta.as_deref()),
            (None, None)
        );
    }

    #[test]
    fn turning_a_plugin_on_adds_its_items_to_the_blocks_and_the_totals() {
        let scan = scan_with_plugin_off();
        let layer_amount = plugin_layer(&with_switches(&scan, &[], &[])).amount.clone();
        let preview = with_switches(&scan, &[], &[REVIEW_KIT_KEY]);

        let added = preview.tokens - 120;
        assert_eq!(
            block_keys(&preview),
            ["core", "skills", CLAUDE_MD, "session-start"]
        );
        assert_eq!((preview.tokens, preview.actual_tokens), (120 + added, 120));
        assert_eq!(layer_amount, cost::compact(added));
        assert!(added > 0);
        assert_eq!(preview.total, format!("≈ {}", cost::compact(120 + added)));
        assert_eq!(
            preview.change,
            Some(format!("≈ 120 → {}", cost::compact(120 + added)))
        );
        assert_eq!(preview.delta, Some(format!("+{}", cost::compact(added))));
        let layer = plugin_layer(&preview);
        assert_eq!((layer.on, layer.turned_off), (true, true));
        assert_eq!(
            layer.hint,
            "Leave review-kit out again, as it is turned off"
        );
    }

    #[test]
    fn switches_no_layer_can_show_change_nothing() {
        let scan = scan_with_plugin_off();

        for (off, on) in [
            (vec!["gone"], vec!["gone"]),
            (vec![REVIEW_KIT_KEY], vec!["user"]),
            (vec![], vec!["plugin:gone@example-tools"]),
        ] {
            let preview = with_switches(&scan, &off, &on);

            assert_eq!(
                (preview.change.clone(), preview.delta.clone()),
                (None, None),
                "{off:?} {on:?}"
            );
            assert_eq!(preview.tokens, 120, "{off:?} {on:?}");
            assert_eq!(
                block_keys(&preview),
                ["core", CLAUDE_MD, "session-start"],
                "{off:?} {on:?}"
            );
        }
    }

    #[test]
    fn the_layers_keep_their_order_whatever_the_switches_are() {
        let scan = scan_with_plugin_off();
        let keys = |preview: &SessionPreview| -> Vec<String> {
            preview
                .layers
                .iter()
                .map(|layer| layer.key.clone())
                .collect()
        };

        let plain = keys(&with_switches(&scan, &[], &[]));

        assert_eq!(plain.len(), 2);
        for (off, on) in [
            (vec!["user"], vec![]),
            (vec![], vec![REVIEW_KIT_KEY]),
            (vec!["user"], vec![REVIEW_KIT_KEY]),
        ] {
            assert_eq!(
                keys(&with_switches(&scan, &off, &on)),
                plain,
                "{off:?} {on:?}"
            );
        }
    }

    #[test]
    fn a_layer_is_switched_when_it_differs_from_the_environment() {
        let scan = scan_with_plugin_off();
        let switched = |off: &[&str], on: &[&str], key: &str| {
            with_switches(&scan, off, on)
                .layers
                .iter()
                .find(|layer| layer.key == key)
                .map(|layer| layer.switched)
                .unwrap()
        };

        for (off, on, key, expected) in [
            (vec![], vec![], "user", false),
            (vec!["user"], vec![], "user", true),
            (vec!["user"], vec![], REVIEW_KIT_KEY, false),
            (vec![], vec![], REVIEW_KIT_KEY, false),
            (vec![], vec![REVIEW_KIT_KEY], REVIEW_KIT_KEY, true),
            (vec![], vec![REVIEW_KIT_KEY], "user", false),
        ] {
            assert_eq!(switched(&off, &on, key), expected, "{off:?} {on:?} {key}");
        }
    }

    #[test]
    fn every_preview_carries_the_lead_text() {
        let plain = preview(&scan_of(Vec::new()), &[]);
        let switched = preview(&user_and_project(), &["project"]);
        let turned_on = with_switches(&scan_with_plugin_off(), &[], &[REVIEW_KIT_KEY]);

        assert!(!plain.lead.is_empty());
        assert_eq!(switched.lead, plain.lead);
        assert_eq!(turned_on.lead, plain.lead);
    }

    #[test]
    fn a_layers_hint_names_what_a_click_does_in_all_four_states() {
        let scan = scan_with_plugin_off();
        let hint = |off: &[&str], on: &[&str], key: &str| {
            let preview = with_switches(&scan, off, on);
            preview
                .layers
                .iter()
                .find(|layer| layer.key == key)
                .map(|layer| layer.hint.clone())
                .unwrap()
        };

        assert_eq!(hint(&[], &[], "user"), "Preview the session without User");
        assert_eq!(
            hint(&["user"], &[], "user"),
            "Put User back into the preview"
        );
        assert_eq!(
            hint(&[], &[], REVIEW_KIT_KEY),
            "review-kit is turned off; preview the session with it"
        );
        assert_eq!(
            hint(&[], &[REVIEW_KIT_KEY], REVIEW_KIT_KEY),
            "Leave review-kit out again, as it is turned off"
        );
    }
}
