//! The text a block shows, in segments: plain text and imported files expanded where their `@path` stands, as
//! Claude Code loads them (block HTML comments left out). Instructions files reach the session as written: Claude
//! Code fills in `$ARGUMENTS` and runs !`command` only in a skill or command it runs, never here.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use ts_rs::TS;

use crate::cost::{self, ContentKind};
use crate::environment::profiles::tildify;
use crate::list::{Places, file_id, import_row_id};
use crate::overview::Link;
use crate::scan::imports::{at_references, code_free_lines};
use crate::scan::{Import, ImportState, without_block_comments};

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase", tag = "kind")]
#[allow(
    clippy::large_enum_variant,
    reason = "built once per preview and serialized; boxing buys nothing"
)]
pub enum PreviewSegment {
    Text {
        text: String,
    },
    /// A file Claude Code reads in place of its `@path`, the first time the block references it.
    Imported {
        /// `@docs/architecture.md`, as written.
        reference: String,
        /// Where the file is: `~/notes/style.md`.
        path: String,
        /// `120`.
        amount: String,
        link: Link,
        content: Vec<PreviewSegment>,
    },
}

/// Where a file's text sits: the row its imports hang below, and the home folder that shortens paths.
pub struct Origin<'a> {
    pub row: &'a str,
    pub places: &'a Places,
    pub home: &'a Path,
}

/// `text` in segments; its loaded `imports` expanded where they are first referenced in the whole block (`seen`).
pub fn segments(
    text: &str,
    imports: &[Import],
    origin: &Origin,
    seen: &mut HashSet<PathBuf>,
) -> Vec<PreviewSegment> {
    let mut found = Vec::new();
    let mut position = 0;
    let mut after_import = false;
    for span in spans(text) {
        if span.start < position {
            continue;
        }
        let written = &text[span.start..span.end];
        let Some(segment) = claim(imports, &span.reference, seen)
            .map(|import| imported(import, written, origin, seen))
        else {
            continue;
        };
        push_text(&mut found, &text[position..span.start], after_import);
        after_import = matches!(segment, PreviewSegment::Imported { .. });
        found.push(segment);
        position = span.end;
    }
    push_text(&mut found, &text[position..], after_import);
    found
}

/// Plain text; the line break right after an expanded file goes, since the file stands as a block of its own.
fn push_text(found: &mut Vec<PreviewSegment>, text: &str, after_import: bool) {
    let text = if after_import {
        text.strip_prefix('\n').unwrap_or(text)
    } else {
        text
    };
    if !text.is_empty() {
        found.push(PreviewSegment::Text { text: text.into() });
    }
}

/// The loaded import `reference` names, unless the block expanded its file already; marks it as expanded.
fn claim<'a>(
    imports: &'a [Import],
    reference: &str,
    seen: &mut HashSet<PathBuf>,
) -> Option<&'a Import> {
    let import = imports
        .iter()
        .find(|import| import.reference == reference && import.state == ImportState::Loaded)?;
    if seen.insert(import.path.clone()) {
        Some(import)
    } else {
        None
    }
}

fn imported(
    import: &Import,
    written: &str,
    origin: &Origin,
    seen: &mut HashSet<PathBuf>,
) -> PreviewSegment {
    let row = import_row_id(origin.row, &import.path);
    let link = Link {
        label: import.reference.clone(),
        detail: String::new(),
        places: Places {
            item: Some(row.clone()),
            file: Some(file_id(&import.path)),
            ..origin.places.clone()
        },
    };
    let inner = Origin {
        row: &row,
        places: origin.places,
        home: origin.home,
    };
    PreviewSegment::Imported {
        reference: written.into(),
        path: tildify(origin.home, &import.path),
        amount: cost::compact(cost::estimate(&import.text, ContentKind::Prose)),
        link,
        content: segments(
            without_block_comments(&import.text).trim_end(),
            &import.imports,
            &inner,
            seen,
        ),
    }
}

struct Span {
    start: usize,
    end: usize,
    reference: String,
}

/// Every import outside fenced blocks and code spans, by where it starts.
fn spans(text: &str) -> Vec<Span> {
    let mut found: Vec<Span> = code_free_lines(text)
        .into_iter()
        .flat_map(|(offset, blanked)| spans_in_line(offset, &blanked))
        .collect();
    found.sort_by_key(|span| span.start);
    found
}

/// The imports of the line at `offset`, its code spans blanked to spaces; `at_references` gives where each path
/// starts, just after its `@`.
fn spans_in_line(offset: usize, blanked: &str) -> Vec<Span> {
    at_references(blanked)
        .into_iter()
        .map(|(start, reference)| Span {
            start: offset + start - 1,
            end: offset + start + reference.len(),
            reference: reference.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/w/home";
    const ROW: &str = "user/claude-md/CLAUDE.md";

    fn prose(tokens: usize) -> String {
        "x".repeat(tokens * 18 / 5)
    }

    fn import(reference: &str, state: ImportState, text: &str, imports: Vec<Import>) -> Import {
        Import {
            reference: reference.into(),
            path: PathBuf::from("/w/home/.claude").join(reference),
            state,
            text: text.into(),
            imports,
        }
    }

    fn loaded_import(reference: &str, text: &str, imports: Vec<Import>) -> Import {
        import(reference, ImportState::Loaded, text, imports)
    }

    fn expand(text: &str, imports: &[Import]) -> Vec<PreviewSegment> {
        let places = Places::default();
        let origin = Origin {
            row: ROW,
            places: &places,
            home: Path::new(HOME),
        };
        segments(text, imports, &origin, &mut HashSet::new())
    }

    fn text(text: &str) -> PreviewSegment {
        PreviewSegment::Text { text: text.into() }
    }

    fn imported(
        reference: &str,
        row: &str,
        amount: &str,
        content: Vec<PreviewSegment>,
    ) -> PreviewSegment {
        let path = format!("/w/home/.claude/{reference}");
        PreviewSegment::Imported {
            reference: format!("@{reference}"),
            path: format!("~/.claude/{reference}"),
            amount: amount.into(),
            link: Link {
                label: reference.into(),
                detail: String::new(),
                places: Places {
                    item: Some(row.into()),
                    file: Some(format!("file:{path}")),
                    ..Places::default()
                },
            },
            content,
        }
    }

    fn row_of(parent: &str, reference: &str) -> String {
        format!("import:{parent}:/w/home/.claude/{reference}")
    }

    #[test]
    fn plain_text_is_one_text_segment() {
        assert_eq!(
            expand("Use tabs.\nKeep it short.\n", &[]),
            vec![text("Use tabs.\nKeep it short.\n")]
        );
        assert_eq!(expand("", &[]), Vec::new());
    }

    #[test]
    fn a_loaded_import_stands_where_it_is_referenced_with_its_text_and_link() {
        let body = prose(20);
        let imports = [loaded_import("docs/a.md", &body, Vec::new())];

        let found = expand("Read @docs/a.md now", &imports);

        assert_eq!(
            found,
            vec![
                text("Read "),
                imported(
                    "docs/a.md",
                    &row_of(ROW, "docs/a.md"),
                    "20",
                    vec![text(&body)]
                ),
                text(" now"),
            ]
        );
    }

    #[test]
    fn an_imports_text_loses_its_trailing_whitespace() {
        let imports = [loaded_import("docs/a.md", "Style notes\n\n", Vec::new())];

        let found = expand("@docs/a.md", &imports);

        let PreviewSegment::Imported { content, .. } = &found[0] else {
            panic!("expected an imported file, got {found:?}");
        };
        assert_eq!(content, &vec![text("Style notes")]);
    }

    #[test]
    fn nested_imports_nest_and_their_row_ids_chain() {
        let inner = prose(10);
        let imports = [loaded_import(
            "docs/a.md",
            "see @docs/b.md",
            vec![loaded_import("docs/b.md", &inner, Vec::new())],
        )];

        let found = expand("@docs/a.md", &imports);

        let row_a = row_of(ROW, "docs/a.md");
        let row_b = row_of(&row_a, "docs/b.md");
        assert_eq!(
            found,
            vec![imported(
                "docs/a.md",
                &row_a,
                "4",
                vec![
                    text("see "),
                    imported("docs/b.md", &row_b, "10", vec![text(&inner)]),
                ]
            )]
        );
    }

    #[test]
    fn a_second_reference_to_the_same_file_in_the_block_stays_text() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];

        let found = expand("@docs/a.md and @docs/a.md", &imports);

        assert_eq!(found.len(), 2);
        assert!(matches!(found[0], PreviewSegment::Imported { .. }));
        assert_eq!(found[1], text(" and @docs/a.md"));
    }

    #[test]
    fn a_file_already_expanded_earlier_in_the_block_stays_text_when_the_next_text_names_it() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];
        let places = Places::default();
        let origin = Origin {
            row: ROW,
            places: &places,
            home: Path::new(HOME),
        };
        let mut seen = HashSet::new();

        let first = segments("@docs/a.md", &imports, &origin, &mut seen);
        let second = segments("again @docs/a.md", &imports, &origin, &mut seen);

        assert!(matches!(first[0], PreviewSegment::Imported { .. }));
        assert_eq!(second, vec![text("again @docs/a.md")]);
    }

    #[test]
    fn imports_that_did_not_load_stay_text() {
        for state in [
            ImportState::Missing,
            ImportState::Unreadable,
            ImportState::TooDeep,
        ] {
            let imports = [import("docs/a.md", state, "", Vec::new())];

            assert_eq!(
                expand("Read @docs/a.md now", &imports),
                vec![text("Read @docs/a.md now")],
                "{state:?}"
            );
        }
    }

    #[test]
    fn a_reference_no_import_matches_stays_text() {
        let imports = [loaded_import("docs/a.md", "x", Vec::new())];

        assert_eq!(
            expand("Read @docs/other.md", &imports),
            vec![text("Read @docs/other.md")]
        );
    }

    #[test]
    fn an_import_in_a_code_span_or_fenced_block_is_not_expanded() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];

        for written in [
            "Write `@docs/a.md` to import.",
            "```\n@docs/a.md\n```\n",
            "~~~md\nsee @docs/a.md\n~~~\n",
        ] {
            assert_eq!(expand(written, &imports), vec![text(written)], "{written}");
        }
    }

    #[test]
    fn the_line_break_right_after_an_expanded_import_is_dropped() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];

        let found = expand("Intro\n@docs/a.md\nOutro\n", &imports);

        assert_eq!(found.len(), 3);
        assert_eq!(found[0], text("Intro\n"));
        assert!(matches!(found[1], PreviewSegment::Imported { .. }));
        assert_eq!(found[2], text("Outro\n"));
    }

    #[test]
    fn only_one_line_break_after_an_import_is_dropped() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];

        let found = expand("@docs/a.md\n\nOutro", &imports);

        assert_eq!(found[1], text("\nOutro"));
    }

    #[test]
    fn placeholders_and_shell_commands_stay_plain_text() {
        for written in [
            "Run with $ARGUMENTS today",
            "Run with $1 and ${VAR} today",
            "Branch: !`git branch --show-current`\n",
            "!`echo $ARGUMENTS ${VAR}`",
            "price ${open and $x here",
            "run !`unclosed",
        ] {
            assert_eq!(expand(written, &[]), vec![text(written)], "{written}");
        }
    }

    #[test]
    fn an_import_in_a_fenced_block_with_markers_stays_text() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];
        let written = "```sh\necho $ARGUMENTS $1 ${VAR} !`ls` @docs/a.md\n```\n";

        assert_eq!(expand(written, &imports), vec![text(written)]);
    }

    #[test]
    fn email_addresses_and_mentions_without_a_slash_or_extension_stay_text() {
        let imports = [
            loaded_import("ana", "x", Vec::new()),
            loaded_import("team", "x", Vec::new()),
            loaded_import("example.com", "x", Vec::new()),
        ];
        let written = "Mail ana@example.com or ask @ana and @team.";

        assert_eq!(expand(written, &imports), vec![text(written)]);
    }

    #[test]
    fn an_imported_files_text_loses_its_block_comments_but_its_amount_counts_the_file_as_read() {
        let file = "<!-- note to self -->\nStyle\n";
        let imports = [loaded_import("docs/a.md", file, Vec::new())];

        let found = expand("@docs/a.md", &imports);

        assert_eq!(
            found,
            vec![imported(
                "docs/a.md",
                &row_of(ROW, "docs/a.md"),
                &cost::compact(cost::estimate(file, ContentKind::Prose)),
                vec![text("Style")]
            )]
        );
    }

    #[test]
    fn markers_in_an_imported_file_stay_plain_text() {
        let imports = [loaded_import("docs/a.md", "Hi $ARGUMENTS", Vec::new())];

        let found = expand("@docs/a.md", &imports);

        assert_eq!(
            found,
            vec![imported(
                "docs/a.md",
                &row_of(ROW, "docs/a.md"),
                "4",
                vec![text("Hi $ARGUMENTS")]
            )]
        );
    }

    #[test]
    fn segments_serialize_with_a_kind_tag_and_camel_case_fields() {
        let imports = [loaded_import("docs/a.md", "Style", Vec::new())];

        let value = serde_json::to_value(expand("A @docs/a.md $1 !`ls`", &imports)).unwrap();

        assert_eq!(
            value[0],
            serde_json::json!({ "kind": "text", "text": "A " })
        );
        assert_eq!(value[1]["kind"], "imported");
        assert_eq!(value[1]["reference"], "@docs/a.md");
        assert_eq!(value[1]["path"], "~/.claude/docs/a.md");
        assert_eq!(
            value[1]["content"],
            serde_json::json!([{ "kind": "text", "text": "Style" }])
        );
        assert_eq!(
            value[2],
            serde_json::json!({ "kind": "text", "text": " $1 !`ls`" })
        );
        assert_eq!(value.as_array().unwrap().len(), 3);
    }
}
