//! The session preview: the blocks a new session starts with, in the order Claude Code assembles them, each with
//! its cost; and layers (one per source or plugin) the owner can switch off to see what the session would cost
//! without them. Switching off writes nothing: the scan is resolved again without the layer's items, so a
//! same-named item of another source can win instead. Pure: `build` takes the scan and what resolving needs.

mod blocks;
pub mod commands;

use std::path::Path;

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, WindowShare};
use crate::environment::{Environment, ItemState, ResolveContext, resolve};
use crate::list::{Icon, source_icon};
use crate::scan::{Scan, Source};

pub use blocks::{PreviewBlock, PreviewLine, blocks};

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct SessionPreview {
    /// What a new session starts with, in order, without the layers that are off.
    pub blocks: Vec<PreviewBlock>,
    /// Every source with an item that loads, in source order; switched-off ones stay.
    pub layers: Vec<PreviewLayer>,
    /// The preview's every-session tokens.
    pub tokens: u32,
    /// `≈ 12k`.
    pub total: String,
    /// The environment's every-session tokens with every layer on.
    pub actual_tokens: u32,
    /// `≈ 18k → 12k` while a layer is off.
    pub change: Option<String>,
    /// `−6k` while a layer is off.
    pub delta: Option<String>,
    pub windows: Vec<WindowShare>,
    /// The preview's share of the primary window: `2.1% of context`.
    pub context: String,
    /// The preview's total is above the warning threshold.
    pub warning: bool,
}

/// A source the preview can leave out.
#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct PreviewLayer {
    /// The source key (`user`, `plugin:review-kit@example-tools`), as the page sends it back to switch it off.
    pub key: String,
    pub label: String,
    pub icon: Icon,
    /// What its items add to every session with every layer on: `2.4k`.
    pub amount: String,
    pub on: bool,
}

/// The preview of `scan` with the sources keyed in `off` left out; `home` shortens paths.
pub fn build(scan: &Scan, context: &ResolveContext, off: &[String], home: &Path) -> SessionPreview {
    let full = resolve(scan, context);
    let layers = layers(&full, off);
    let any_off = layers.iter().any(|layer| !layer.on);
    let partial = any_off.then(|| resolve(&without(scan, off), context));
    let shown = partial.as_ref().unwrap_or(&full);
    let actual = full.totals.every_session;
    let tokens = shown.totals.every_session;
    SessionPreview {
        blocks: blocks(shown, scan, home),
        layers,
        tokens,
        total: shown.totals.label.clone(),
        actual_tokens: actual,
        change: any_off.then(|| {
            format!(
                "{} → {}",
                cost::format_tokens(actual),
                cost::compact(tokens)
            )
        }),
        delta: any_off.then(|| delta(actual, tokens)),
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

fn layers(environment: &Environment, off: &[String]) -> Vec<PreviewLayer> {
    let mut sources: Vec<&Source> = Vec::new();
    for item in environment
        .items
        .iter()
        .filter(|item| item.state == ItemState::Active)
    {
        if !sources.contains(&&item.source) {
            sources.push(&item.source);
        }
    }
    sources
        .into_iter()
        .map(|source| {
            let key = source.key();
            let tokens: u32 = environment
                .items
                .iter()
                .filter(|item| item.state == ItemState::Active && item.source == *source)
                .map(|item| item.cost.every_session)
                .sum();
            PreviewLayer {
                on: !off.contains(&key),
                key,
                label: source.label(),
                icon: source_icon(source),
                amount: cost::compact(tokens),
            }
        })
        .collect()
}

/// The scan without the items of the sources keyed in `off`.
fn without(scan: &Scan, off: &[String]) -> Scan {
    Scan {
        items: scan
            .items
            .iter()
            .filter(|item| !off.contains(&item.source.key()))
            .cloned()
            .collect(),
        problems: scan.problems.clone(),
        connectors_pending: scan.connectors_pending,
        plugins: scan.plugins.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;
    use crate::claude_paths::ClaudePaths;
    use crate::cost::{CORE_NOTE, Category};
    use crate::environment::ProfileInfo;
    use crate::list::Places;
    use crate::overview::Link;
    use crate::scan::{Field, Import, ImportState, Item, ItemType};

    const HOME: &str = "/w/home";
    const CORE: u32 = 100;
    const CLAUDE_MD: &str = "user/claude-md/CLAUDE.md";

    fn context(core: u32) -> ResolveContext {
        let paths = ClaudePaths::in_world(Path::new("/w"));
        ResolveContext {
            profile: ProfileInfo::new(&paths, &paths.default_profile()),
            project: None,
            core_tokens: core,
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

    fn preview(scan: &Scan, off: &[&str]) -> SessionPreview {
        let off: Vec<String> = off.iter().map(|key| key.to_string()).collect();
        build(scan, &context(CORE), &off, Path::new(HOME))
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

    #[test]
    fn a_session_starts_with_the_core_and_nothing_else_when_nothing_loads() {
        let preview = preview(&scan_of(Vec::new()), &[]);

        assert_eq!(
            preview.blocks,
            vec![PreviewBlock {
                key: "core".into(),
                title: "Claude Code core".into(),
                subtitle: CORE_NOTE.into(),
                category: Category::Core,
                tokens: CORE,
                amount: "≈ 100".into(),
                link: None,
                lines: Vec::new(),
            }]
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
                (CLAUDE_MD, Category::ContextFiles),
                ("user/rule/style", Category::ContextFiles),
                ("memory/memory/MEMORY.md", Category::Memory),
                ("skills", Category::Skills),
                ("agents", Category::Agents),
                ("mcp", Category::Mcp),
                ("user/output-style/concise", Category::OutputStyle),
            ]
        );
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

        let listings: Vec<(&str, &str, u32, &str, Vec<(&str, &str, u32)>)> = preview.blocks[1..]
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
                (
                    "skills",
                    "Skills (2)",
                    11,
                    "≈ 11",
                    vec![("Release", "6", 0), ("Standup", "5", 0)]
                ),
                ("agents", "Agents (1)", 7, "≈ 7", vec![("Reviewer", "7", 0)]),
                ("mcp", "MCP tools (1)", 7, "≈ 7", vec![("db", "7", 0)]),
            ]
        );
        assert!(preview.blocks[1..].iter().all(|block| block.link.is_none()));
        assert_eq!(
            preview.blocks[1].subtitle,
            "Listed in the Skill tool; the instructions load when used"
        );
    }

    #[test]
    fn blocks_that_would_be_empty_are_left_out() {
        let when_used_only = Item {
            paths: vec!["*.ts".into()],
            ..rule(Source::User, "typescript", 10)
        };
        for (items, expected) in [
            (vec![when_used_only], vec!["core"]),
            (vec![claude_md(20)], vec!["core", CLAUDE_MD]),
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
                },
                PreviewLayer {
                    key: "project".into(),
                    label: "Project".into(),
                    icon: Icon::Project,
                    amount: "10".into(),
                    on: true,
                },
                PreviewLayer {
                    key: "plugin:review-kit@example-tools".into(),
                    label: "review-kit".into(),
                    icon: Icon::Plugin,
                    amount: "5".into(),
                    on: true,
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
        assert_eq!(block_keys(&preview), ["core"]);
    }

    #[test]
    fn switching_a_layer_off_drops_its_blocks_and_tokens_and_reports_the_change() {
        let preview = preview(&user_and_project(), &["project"]);

        assert_eq!(block_keys(&preview), ["core", CLAUDE_MD]);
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
            ["<1%", "<1%"]
        );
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
            ["core", CLAUDE_MD, "project/rule/api"]
        );
    }

    #[test]
    fn switching_every_layer_off_leaves_the_core() {
        let preview = preview(&user_and_project(), &["user", "project"]);

        assert_eq!(block_keys(&preview), ["core"]);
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

        assert_eq!(block_keys(&preview), ["core", "skills"]);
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
        let context = context(70_000);
        let build_off = |off: &[&str]| {
            let off: Vec<String> = off.iter().map(|key| key.to_string()).collect();
            build(&scan, &context, &off, Path::new(HOME))
        };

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
        let build_off = |off: &[&str]| {
            let off: Vec<String> = off.iter().map(|key| key.to_string()).collect();
            build(&scan, &context, &off, Path::new(HOME))
        };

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
            })
        );
    }
}
