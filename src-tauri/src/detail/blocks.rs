//! The block tree the page renders Markdown from (ADR 0018): headings with ids, paragraphs, lists, code, quotes,
//! tables and rules; inline text with emphasis, code, links and images as structured data. Raw HTML is text.

use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Block {
    /// `id` is unique within the document; the Outline and folding refer to it.
    Heading {
        level: u8,
        id: String,
        content: Vec<Inline>,
    },
    Paragraph {
        content: Vec<Inline>,
    },
    List {
        ordered: bool,
        #[ts(type = "number | null")]
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Code {
        language: Option<String>,
        text: String,
    },
    Quote {
        blocks: Vec<Block>,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Rule,
    /// An HTML block, shown as its text.
    Html {
        text: String,
    },
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    /// A task list item's box; `None` for a plain item.
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Inline {
    Text {
        text: String,
    },
    Code {
        text: String,
    },
    Emphasis {
        content: Vec<Inline>,
    },
    Strong {
        content: Vec<Inline>,
    },
    Strike {
        content: Vec<Inline>,
    },
    /// `external` links (https only) open in the browser through `open_url`; others show their target.
    Link {
        href: String,
        external: bool,
        content: Vec<Inline>,
    },
    /// Never loaded: shown as its alt text and path.
    Image {
        alt: String,
        src: String,
    },
    Break,
}

/// A heading as the Outline lists it.
#[derive(Serialize, TS, Debug, Clone, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct OutlineEntry {
    pub id: String,
    pub level: u8,
    pub text: String,
}

/// The plain text of inline content.
pub fn plain_text(content: &[Inline]) -> String {
    let mut text = String::new();
    for inline in content {
        match inline {
            Inline::Text { text: part } | Inline::Code { text: part } => text.push_str(part),
            Inline::Emphasis { content }
            | Inline::Strong { content }
            | Inline::Strike { content }
            | Inline::Link { content, .. } => text.push_str(&plain_text(content)),
            Inline::Image { alt, .. } => text.push_str(alt),
            Inline::Break => text.push(' '),
        }
    }
    text
}

/// The document's headings, top level only (headings inside quotes and lists don't fold the document).
pub fn outline(blocks: &[Block]) -> Vec<OutlineEntry> {
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading { level, id, content } => Some(OutlineEntry {
                id: id.clone(),
                level: *level,
                text: plain_text(content).trim().to_string(),
            }),
            _ => None,
        })
        .collect()
}

/// `Release Notes` → `release-notes`; letters and digits kept, the rest joined by single dashes.
pub fn slugify(text: &str) -> String {
    let mut slug = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "section".into()
    } else {
        slug.into()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn text(text: &str) -> Inline {
        Inline::Text { text: text.into() }
    }

    fn heading(level: u8, id: &str, content: Vec<Inline>) -> Block {
        Block::Heading {
            level,
            id: id.into(),
            content,
        }
    }

    #[test]
    fn a_slug_keeps_letters_and_digits_and_joins_the_rest_with_single_dashes() {
        for (input, expected) in [
            ("Release Notes", "release-notes"),
            ("  Hello,   World!  ", "hello-world"),
            ("v2.0 (beta)", "v2-0-beta"),
            ("Über uns", "über-uns"),
            ("a--b", "a-b"),
        ] {
            assert_eq!(slugify(input), expected, "{input:?}");
        }
    }

    #[test]
    fn a_text_without_letters_or_digits_slugs_to_section() {
        for input in ["", "   ", "---", "?!"] {
            assert_eq!(slugify(input), "section", "{input:?}");
        }
    }

    #[test]
    fn plain_text_flattens_every_inline_to_its_words() {
        let content = vec![
            text("Run "),
            Inline::Code { text: "ls".into() },
            text(" "),
            Inline::Strong {
                content: vec![text("now")],
            },
            Inline::Break,
            Inline::Link {
                href: "https://example.com".into(),
                external: true,
                content: vec![text("docs")],
            },
            text(" "),
            Inline::Image {
                alt: "chart".into(),
                src: "chart.png".into(),
            },
            text(" "),
            Inline::Emphasis {
                content: vec![text("a")],
            },
            Inline::Strike {
                content: vec![text("b")],
            },
        ];

        assert_eq!(plain_text(&content), "Run ls now docs chart ab");
    }

    #[test]
    fn the_outline_lists_the_top_level_headings_with_their_plain_text() {
        let blocks = vec![
            heading(
                1,
                "title",
                vec![text("  Title "), Inline::Code { text: "x".into() }],
            ),
            Block::Paragraph {
                content: vec![text("body")],
            },
            heading(2, "setup", vec![text("Setup")]),
        ];

        assert_eq!(
            outline(&blocks),
            [
                OutlineEntry {
                    id: "title".into(),
                    level: 1,
                    text: "Title x".into(),
                },
                OutlineEntry {
                    id: "setup".into(),
                    level: 2,
                    text: "Setup".into(),
                },
            ]
        );
    }

    #[test]
    fn headings_inside_quotes_and_lists_stay_out_of_the_outline() {
        let blocks = vec![
            Block::Quote {
                blocks: vec![heading(1, "quoted", vec![text("Quoted")])],
            },
            Block::List {
                ordered: false,
                start: None,
                items: vec![ListItem {
                    checked: None,
                    blocks: vec![heading(2, "listed", vec![text("Listed")])],
                }],
            },
        ];

        assert_eq!(outline(&blocks), Vec::<OutlineEntry>::new());
    }

    #[test]
    fn blocks_and_inlines_serialize_with_camel_case_tags_the_page_switches_on() {
        let block = Block::Table {
            align: vec![Align::Left, Align::None],
            head: vec![vec![text("a")], vec![text("b")]],
            rows: vec![vec![
                vec![Inline::Break],
                vec![Inline::Link {
                    href: "docs/a.md".into(),
                    external: false,
                    content: vec![text("a")],
                }],
            ]],
        };
        let list = Block::List {
            ordered: true,
            start: Some(3),
            items: vec![ListItem {
                checked: Some(true),
                blocks: vec![Block::Rule],
            }],
        };

        assert_eq!(
            serde_json::to_value(&block).unwrap(),
            json!({
                "kind": "table",
                "align": ["left", "none"],
                "head": [[{ "kind": "text", "text": "a" }], [{ "kind": "text", "text": "b" }]],
                "rows": [[
                    [{ "kind": "break" }],
                    [{
                        "kind": "link",
                        "href": "docs/a.md",
                        "external": false,
                        "content": [{ "kind": "text", "text": "a" }]
                    }]
                ]],
            })
        );
        assert_eq!(
            serde_json::to_value(&list).unwrap(),
            json!({
                "kind": "list",
                "ordered": true,
                "start": 3,
                "items": [{ "checked": true, "blocks": [{ "kind": "rule" }] }],
            })
        );
    }
}
