//! Markdown (CommonMark with tables, strike-through and task lists) → the block tree (ADR 0018). A YAML
//! frontmatter block is left out; raw HTML stays text; links and images stay data.

mod containers;

use std::collections::HashSet;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use super::blocks::{Block, Inline, plain_text, slugify};
use containers::{Container, ContainerKind};

pub fn parse(text: &str) -> Vec<Block> {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut builder = Builder::default();
    for event in Parser::new_ext(text, options) {
        builder.event(event);
    }
    builder.finish()
}

#[derive(Default)]
struct Builder {
    /// Open containers, innermost last; the root is implicit below them.
    containers: Vec<Container>,
    root: Vec<Block>,
    /// Open inline spans, innermost last.
    spans: Vec<Span>,
    heading_ids: HashSet<String>,
    code: Option<(Option<String>, String)>,
    html: Option<String>,
    in_metadata: bool,
}

struct Span {
    kind: SpanKind,
    content: Vec<Inline>,
}

enum SpanKind {
    Paragraph,
    /// Inline content that came without a paragraph (a tight list item).
    Implicit,
    Heading(u8),
    Emphasis,
    Strong,
    Strike,
    /// Superscript, subscript: their text only.
    Plain,
    Link(String),
    Image(String),
    Cell,
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) => self.push_inline(Inline::Code { text: text.into() }),
            Event::Html(text) => match &mut self.html {
                Some(html) => html.push_str(&text),
                None => self.push_text(&text),
            },
            Event::InlineHtml(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                self.push_text(&text)
            }
            Event::FootnoteReference(label) => self.push_text(&format!("[^{label}]")),
            Event::SoftBreak => self.push_text(" "),
            Event::HardBreak => self.push_inline(Inline::Break),
            Event::Rule => self.push_block(Block::Rule),
            Event::TaskListMarker(checked) => {
                if let Some(Container {
                    kind: ContainerKind::Item { checked: marker },
                    ..
                }) = self.containers.last_mut()
                {
                    *marker = Some(checked);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph => self.open_span(SpanKind::Paragraph),
            Tag::Heading { level, .. } => self.open_span(SpanKind::Heading(level as u8)),
            Tag::BlockQuote(_) | Tag::FootnoteDefinition(_) => self.open(ContainerKind::Quote),
            Tag::CodeBlock(kind) => {
                self.close_implicit();
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .map(String::from)
                        .filter(|language| !language.is_empty()),
                    CodeBlockKind::Indented => None,
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => {
                self.close_implicit();
                self.html = Some(String::new());
            }
            Tag::List(_) | Tag::Item | Tag::Table(_) | Tag::TableHead | Tag::TableRow => {
                self.start_container(tag)
            }
            Tag::TableCell => self.spans.push(Span::new(SpanKind::Cell)),
            Tag::Emphasis => self.spans.push(Span::new(SpanKind::Emphasis)),
            Tag::Strong => self.spans.push(Span::new(SpanKind::Strong)),
            Tag::Strikethrough => self.spans.push(Span::new(SpanKind::Strike)),
            Tag::Superscript | Tag::Subscript => self.spans.push(Span::new(SpanKind::Plain)),
            Tag::Link { dest_url, .. } => {
                self.spans.push(Span::new(SpanKind::Link(dest_url.into())))
            }
            Tag::Image { dest_url, .. } => {
                self.spans.push(Span::new(SpanKind::Image(dest_url.into())))
            }
            Tag::MetadataBlock(_) => self.in_metadata = true,
            Tag::DefinitionList | Tag::DefinitionListTitle | Tag::DefinitionListDefinition => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if let Some(span) = self.spans.pop() {
                    self.push_block(Block::Paragraph {
                        content: span.content,
                    });
                }
            }
            TagEnd::Heading(_) => {
                if let Some(Span {
                    kind: SpanKind::Heading(level),
                    content,
                }) = self.spans.pop()
                {
                    let id = self.heading_id(&plain_text(&content));
                    self.push_block(Block::Heading { level, id, content });
                }
            }
            TagEnd::CodeBlock => {
                if let Some((language, text)) = self.code.take() {
                    let text = text.strip_suffix('\n').unwrap_or(&text).to_string();
                    self.push_block(Block::Code { language, text });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(text) = self.html.take() {
                    self.push_block(Block::Html {
                        text: text.trim_end().to_string(),
                    });
                }
            }
            TagEnd::BlockQuote(_) | TagEnd::FootnoteDefinition => {
                if let Some(container) = self.close() {
                    self.push_block(Block::Quote {
                        blocks: container.blocks,
                    });
                }
            }
            TagEnd::List(_)
            | TagEnd::Item
            | TagEnd::Table
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::TableCell => self.end_container(tag),
            TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::Link
            | TagEnd::Image => self.close_span(),
            TagEnd::MetadataBlock(_) => self.in_metadata = false,
            TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition => {}
        }
    }

    fn text(&mut self, text: &str) {
        if self.in_metadata {
            return;
        }
        if let Some((_, code)) = &mut self.code {
            code.push_str(text);
        } else if let Some(html) = &mut self.html {
            html.push_str(text);
        } else {
            self.push_text(text);
        }
    }

    fn push_text(&mut self, text: &str) {
        self.push_inline(Inline::Text { text: text.into() });
    }

    /// Adds to the innermost span, opening an implicit paragraph when none is open; neighboring text merges.
    fn push_inline(&mut self, inline: Inline) {
        if self.spans.is_empty() {
            self.spans.push(Span::new(SpanKind::Implicit));
        }
        let content = &mut self.spans.last_mut().expect("a span is open").content;
        if let (Some(Inline::Text { text: last }), Inline::Text { text }) =
            (content.last_mut(), &inline)
        {
            last.push_str(text);
        } else {
            content.push(inline);
        }
    }

    fn close_span(&mut self) {
        let Some(span) = self.spans.pop() else {
            return;
        };
        let content = span.content;
        match span.kind {
            SpanKind::Emphasis => self.push_inline(Inline::Emphasis { content }),
            SpanKind::Strong => self.push_inline(Inline::Strong { content }),
            SpanKind::Strike => self.push_inline(Inline::Strike { content }),
            SpanKind::Link(href) => self.push_inline(Inline::Link {
                external: href.starts_with("https://"),
                href,
                content,
            }),
            SpanKind::Image(src) => self.push_inline(Inline::Image {
                alt: plain_text(&content),
                src,
            }),
            _ => content
                .into_iter()
                .for_each(|inline| self.push_inline(inline)),
        }
    }

    fn open_span(&mut self, kind: SpanKind) {
        self.close_implicit();
        self.spans.push(Span::new(kind));
    }

    /// Ends the paragraph a tight list item's text opened, before a block follows it.
    fn close_implicit(&mut self) {
        if matches!(
            self.spans.last(),
            Some(Span {
                kind: SpanKind::Implicit,
                ..
            })
        ) && let Some(span) = self.spans.pop()
        {
            self.add_block(Block::Paragraph {
                content: span.content,
            });
        }
    }

    fn push_block(&mut self, block: Block) {
        self.close_implicit();
        self.add_block(block);
    }

    fn add_block(&mut self, block: Block) {
        match self.containers.last_mut() {
            Some(container) => container.blocks.push(block),
            None => self.root.push(block),
        }
    }

    fn open(&mut self, kind: ContainerKind) {
        self.close_implicit();
        self.containers.push(Container {
            kind,
            blocks: Vec::new(),
        });
    }

    fn close(&mut self) -> Option<Container> {
        self.close_implicit();
        self.containers.pop()
    }

    fn top_kind(&mut self) -> Option<&mut ContainerKind> {
        self.containers
            .last_mut()
            .map(|container| &mut container.kind)
    }

    /// A heading's id from its text; a taken id gets the first free suffix `-2`, `-3`, ….
    fn heading_id(&mut self, text: &str) -> String {
        let base = slugify(text);
        let mut id = base.clone();
        let mut suffix = 1;
        while self.heading_ids.contains(&id) {
            suffix += 1;
            id = format!("{base}-{suffix}");
        }
        self.heading_ids.insert(id.clone());
        id
    }

    fn finish(mut self) -> Vec<Block> {
        self.close_implicit();
        while let Some(container) = self.containers.pop() {
            self.root.extend(container.blocks);
        }
        self.root
    }
}

impl Span {
    fn new(kind: SpanKind) -> Self {
        Self {
            kind,
            content: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detail::blocks::{Align, ListItem, outline};

    fn t(text: &str) -> Inline {
        Inline::Text { text: text.into() }
    }

    fn paragraph(content: Vec<Inline>) -> Block {
        Block::Paragraph { content }
    }

    fn heading(level: u8, id: &str, text: &str) -> Block {
        Block::Heading {
            level,
            id: id.into(),
            content: vec![t(text)],
        }
    }

    fn item(checked: Option<bool>, blocks: Vec<Block>) -> ListItem {
        ListItem { checked, blocks }
    }

    #[test]
    fn nothing_parses_to_no_blocks() {
        assert_eq!(parse(""), Vec::<Block>::new());
    }

    #[test]
    fn headings_carry_their_level_and_an_id_made_from_their_text() {
        assert_eq!(
            parse("# Release Notes\n\n### Setup & Run"),
            [
                heading(1, "release-notes", "Release Notes"),
                heading(3, "setup-run", "Setup & Run"),
            ]
        );
    }

    #[test]
    fn repeated_headings_get_numbered_ids() {
        assert_eq!(
            parse("## Lists\n\n## Lists\n\n## lists"),
            [
                heading(2, "lists", "Lists"),
                heading(2, "lists-2", "Lists"),
                heading(2, "lists-3", "lists"),
            ]
        );
    }

    #[test]
    fn a_numbered_id_never_repeats_an_id_a_heading_already_has() {
        assert_eq!(
            parse("## Lists\n\n## Lists\n\n## Lists 2"),
            [
                heading(2, "lists", "Lists"),
                heading(2, "lists-2", "Lists"),
                heading(2, "lists-2-2", "Lists 2"),
            ]
        );
    }

    #[test]
    fn a_heading_id_comes_from_the_plain_text_of_its_inline_content() {
        assert_eq!(
            parse("## The `ls` *command*"),
            [Block::Heading {
                level: 2,
                id: "the-ls-command".into(),
                content: vec![
                    t("The "),
                    Inline::Code { text: "ls".into() },
                    t(" "),
                    Inline::Emphasis {
                        content: vec![t("command")]
                    },
                ],
            }]
        );
    }

    #[test]
    fn emphasis_strong_strike_through_and_code_nest_as_inlines() {
        assert_eq!(
            parse("**bold** *em* ~~gone~~ `code` ***both***"),
            [paragraph(vec![
                Inline::Strong {
                    content: vec![t("bold")]
                },
                t(" "),
                Inline::Emphasis {
                    content: vec![t("em")]
                },
                t(" "),
                Inline::Strike {
                    content: vec![t("gone")]
                },
                t(" "),
                Inline::Code {
                    text: "code".into()
                },
                t(" "),
                Inline::Emphasis {
                    content: vec![Inline::Strong {
                        content: vec![t("both")]
                    }]
                },
            ])]
        );
    }

    #[test]
    fn only_https_links_are_external() {
        assert_eq!(
            parse("[a](https://example.com/a) [b](http://example.com) [c](docs/c.md) [d](#top)"),
            [paragraph(vec![
                Inline::Link {
                    href: "https://example.com/a".into(),
                    external: true,
                    content: vec![t("a")],
                },
                t(" "),
                Inline::Link {
                    href: "http://example.com".into(),
                    external: false,
                    content: vec![t("b")],
                },
                t(" "),
                Inline::Link {
                    href: "docs/c.md".into(),
                    external: false,
                    content: vec![t("c")],
                },
                t(" "),
                Inline::Link {
                    href: "#top".into(),
                    external: false,
                    content: vec![t("d")],
                },
            ])]
        );
    }

    #[test]
    fn an_image_keeps_its_alt_text_and_source_as_data() {
        assert_eq!(
            parse("![A *sales* chart](img/chart.png)"),
            [paragraph(vec![Inline::Image {
                alt: "A sales chart".into(),
                src: "img/chart.png".into(),
            }])]
        );
    }

    #[test]
    fn a_soft_break_is_a_space_and_a_hard_break_is_a_break() {
        assert_eq!(parse("one\ntwo"), [paragraph(vec![t("one two")])]);
        assert_eq!(
            parse("one  \ntwo"),
            [paragraph(vec![t("one"), Inline::Break, t("two")])]
        );
    }

    #[test]
    fn tight_list_items_hold_a_paragraph_each() {
        assert_eq!(
            parse("- one\n- two"),
            [Block::List {
                ordered: false,
                start: None,
                items: vec![
                    item(None, vec![paragraph(vec![t("one")])]),
                    item(None, vec![paragraph(vec![t("two")])]),
                ],
            }]
        );
    }

    #[test]
    fn a_nested_list_follows_the_text_of_its_parent_item() {
        assert_eq!(
            parse("- a\n  - b\n- c"),
            [Block::List {
                ordered: false,
                start: None,
                items: vec![
                    item(
                        None,
                        vec![
                            paragraph(vec![t("a")]),
                            Block::List {
                                ordered: false,
                                start: None,
                                items: vec![item(None, vec![paragraph(vec![t("b")])])],
                            },
                        ]
                    ),
                    item(None, vec![paragraph(vec![t("c")])]),
                ],
            }]
        );
    }

    #[test]
    fn an_ordered_list_keeps_the_number_it_starts_at() {
        assert_eq!(
            parse("3. three\n4. four"),
            [Block::List {
                ordered: true,
                start: Some(3),
                items: vec![
                    item(None, vec![paragraph(vec![t("three")])]),
                    item(None, vec![paragraph(vec![t("four")])]),
                ],
            }]
        );
    }

    #[test]
    fn task_items_carry_their_box_and_plain_items_none() {
        assert_eq!(
            parse("- [x] done\n- [ ] todo\n- plain"),
            [Block::List {
                ordered: false,
                start: None,
                items: vec![
                    item(Some(true), vec![paragraph(vec![t("done")])]),
                    item(Some(false), vec![paragraph(vec![t("todo")])]),
                    item(None, vec![paragraph(vec![t("plain")])]),
                ],
            }]
        );
    }

    #[test]
    fn a_table_keeps_its_alignment_head_and_rows() {
        let blocks =
            parse("| a | b | c | d |\n|---|:--|:-:|--:|\n| 1 | **2** | 3 | 4 |\n| 5 | 6 | 7 | 8 |");

        assert_eq!(
            blocks,
            [Block::Table {
                align: vec![Align::None, Align::Left, Align::Center, Align::Right],
                head: vec![vec![t("a")], vec![t("b")], vec![t("c")], vec![t("d")]],
                rows: vec![
                    vec![
                        vec![t("1")],
                        vec![Inline::Strong {
                            content: vec![t("2")]
                        }],
                        vec![t("3")],
                        vec![t("4")],
                    ],
                    vec![vec![t("5")], vec![t("6")], vec![t("7")], vec![t("8")]],
                ],
            }]
        );
    }

    #[test]
    fn a_fenced_code_block_keeps_its_language_and_loses_its_final_newline() {
        assert_eq!(
            parse("```rust\nfn main() {}\n\nfn two() {}\n```"),
            [Block::Code {
                language: Some("rust".into()),
                text: "fn main() {}\n\nfn two() {}".into(),
            }]
        );
    }

    #[test]
    fn a_code_block_has_the_first_word_of_its_info_string_as_language_or_none() {
        for (source, language, text) in [
            (
                "```ts title=a.ts\nlet x = 1;\n```",
                Some("ts"),
                "let x = 1;",
            ),
            ("```\nplain\n```", None, "plain"),
            ("    indented\n    code", None, "indented\ncode"),
        ] {
            assert_eq!(
                parse(source),
                [Block::Code {
                    language: language.map(String::from),
                    text: text.into(),
                }],
                "{source:?}"
            );
        }
    }

    #[test]
    fn a_quote_holds_its_blocks_and_a_rule_stands_alone() {
        assert_eq!(
            parse("> quoted\n>\n> - item\n\n---\n\nafter"),
            [
                Block::Quote {
                    blocks: vec![
                        paragraph(vec![t("quoted")]),
                        Block::List {
                            ordered: false,
                            start: None,
                            items: vec![item(None, vec![paragraph(vec![t("item")])])],
                        },
                    ],
                },
                Block::Rule,
                paragraph(vec![t("after")]),
            ]
        );
    }

    #[test]
    fn an_html_block_becomes_its_text() {
        assert_eq!(
            parse("<div>\nhi <b>there</b>\n</div>\n\nafter"),
            [
                Block::Html {
                    text: "<div>\nhi <b>there</b>\n</div>".into()
                },
                paragraph(vec![t("after")]),
            ]
        );
    }

    #[test]
    fn inline_html_stays_text_inside_its_paragraph() {
        assert_eq!(
            parse("a <b>bold</b> b"),
            [paragraph(vec![t("a <b>bold</b> b")])]
        );
    }

    #[test]
    fn a_yaml_frontmatter_block_is_left_out() {
        assert_eq!(
            parse("---\nname: x\ndescription: y\n---\n\n# Hi\n\ntext"),
            [heading(1, "hi", "Hi"), paragraph(vec![t("text")])]
        );
    }

    #[test]
    fn the_outline_of_a_parsed_document_lists_headings_but_not_those_in_quotes() {
        let blocks = parse("# One\n\n> ## Quoted\n\n## Two\n\n## Two");

        let outlined = outline(&blocks);
        let entries: Vec<(&str, u8, &str)> = outlined
            .iter()
            .map(|entry| (entry.id.as_str(), entry.level, entry.text.as_str()))
            .collect();
        assert_eq!(
            entries,
            [("one", 1, "One"), ("two", 2, "Two"), ("two-2", 2, "Two")]
        );
    }
}
