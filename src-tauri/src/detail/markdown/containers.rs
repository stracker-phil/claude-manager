//! The Markdown builder's lists and tables: opening them, collecting their items, rows and cells, and closing
//! them into blocks.

use pulldown_cmark::{Alignment, Tag, TagEnd};

use super::Builder;
use crate::detail::blocks::{Align, Block, Inline, ListItem};

pub(super) struct Container {
    pub(super) kind: ContainerKind,
    pub(super) blocks: Vec<Block>,
}

pub(super) enum ContainerKind {
    Quote,
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Item {
        checked: Option<bool>,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        row: Vec<Vec<Inline>>,
    },
}

impl Builder {
    pub(super) fn start_container(&mut self, tag: Tag) {
        match tag {
            Tag::List(start) => self.open(ContainerKind::List {
                start,
                items: Vec::new(),
            }),
            Tag::Item => self.open(ContainerKind::Item { checked: None }),
            Tag::Table(alignments) => self.open(ContainerKind::Table {
                align: alignments.into_iter().map(align).collect(),
                head: Vec::new(),
                rows: Vec::new(),
                row: Vec::new(),
            }),
            Tag::TableHead | Tag::TableRow => {
                if let Some(ContainerKind::Table { row, .. }) = self.top_kind() {
                    row.clear();
                }
            }
            _ => {}
        }
    }

    pub(super) fn end_container(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::List(ordered) => {
                if let Some(Container {
                    kind: ContainerKind::List { start, items },
                    ..
                }) = self.close()
                {
                    self.push_block(Block::List {
                        ordered,
                        start: start.filter(|_| ordered),
                        items,
                    });
                }
            }
            TagEnd::Item => {
                if let Some(Container {
                    kind: ContainerKind::Item { checked },
                    blocks,
                }) = self.close()
                    && let Some(ContainerKind::List { items, .. }) = self.top_kind()
                {
                    items.push(ListItem { checked, blocks });
                }
            }
            TagEnd::Table => {
                if let Some(Container {
                    kind:
                        ContainerKind::Table {
                            align, head, rows, ..
                        },
                    ..
                }) = self.close()
                {
                    self.push_block(Block::Table { align, head, rows });
                }
            }
            TagEnd::TableHead => {
                if let Some(ContainerKind::Table { head, row, .. }) = self.top_kind() {
                    *head = std::mem::take(row);
                }
            }
            TagEnd::TableRow => {
                if let Some(ContainerKind::Table { rows, row, .. }) = self.top_kind() {
                    rows.push(std::mem::take(row));
                }
            }
            TagEnd::TableCell => {
                if let Some(span) = self.spans.pop()
                    && let Some(ContainerKind::Table { row, .. }) = self.top_kind()
                {
                    row.push(span.content);
                }
            }
            _ => {}
        }
    }
}

fn align(alignment: Alignment) -> Align {
    match alignment {
        Alignment::None => Align::None,
        Alignment::Left => Align::Left,
        Alignment::Center => Align::Center,
        Alignment::Right => Align::Right,
    }
}
