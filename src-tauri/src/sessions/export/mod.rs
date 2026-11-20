//! A past session shared as a file: a range of its turns at a detail level, with private details left out, as
//! Markdown, a console-like HTML page, or a console card as SVG or PNG; written where the owner chooses
//! (ADR 0044).

mod card;
mod file;
mod html;
mod markdown;
pub mod redact;
mod text;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::transcript::TranscriptEntry;
use super::turns::{Turn, TurnBlock};
use crate::error::{AppError, AppResult};
pub use file::write_file;
use redact::Redactor;

#[derive(Deserialize, Serialize, TS, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum DetailLevel {
    /// The prompts, one activity line per turn and Claude's closing answers.
    #[default]
    Story,
    /// Adds Claude's in-between answers and one line per tool call.
    Steps,
    /// Adds what the tool calls returned.
    Full,
}

#[derive(Deserialize, Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Markdown,
    Html,
    Svg,
    Png,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Svg => "svg",
            ExportFormat::Png => "png",
        }
    }

    fn is_image(self) -> bool {
        matches!(self, ExportFormat::Svg | ExportFormat::Png)
    }
}

#[derive(Deserialize, Serialize, TS, Debug, Clone, Copy, PartialEq, Eq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Redaction {
    /// The home folder's path is written as `~`.
    pub home: bool,
    /// What tool calls returned is left out, even at the Full level.
    pub results: bool,
    /// Email addresses and token-like strings are masked.
    pub secrets: bool,
}

#[derive(Deserialize, Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub id: String,
    pub format: ExportFormat,
    pub level: DetailLevel,
    /// The first and last block of the session detail's `turns` to share, both included.
    pub first: usize,
    pub last: usize,
    /// Blocks inside the range that are left out.
    pub hidden: Vec<usize>,
    pub redaction: Redaction,
}

#[derive(Serialize, TS, Debug, Clone, PartialEq)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct ExportPreview {
    /// The Markdown exactly as it is saved; empty for the other formats.
    pub text: String,
    /// The console card the other formats look like, as SVG; empty for Markdown.
    pub card: String,
    /// The card shows only the first lines of the range, or an image can't take the range.
    pub note: Option<String>,
    /// Saving would be refused: the range is too long for an image.
    pub refused: bool,
    pub file_name: String,
}

/// What a shared session shows above its turns.
#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    pub title: String,
    /// `Nov 16, 2026 · claude-opus-5-5`.
    pub meta: String,
}

/// The session's heading and turns, redacted and cut to one request's range and level.
pub struct Export {
    heading: Heading,
    blocks: Vec<TurnBlock>,
    format: ExportFormat,
}

impl Export {
    pub fn new(
        heading: &Heading,
        turns: &[TurnBlock],
        request: &ExportRequest,
        home: &str,
    ) -> Self {
        let redactor = Redactor {
            home: request.redaction.home.then(|| home.to_string()),
            secrets: request.redaction.secrets,
        };
        Export {
            heading: Heading {
                title: redactor.apply(&heading.title),
                meta: redactor.apply(&heading.meta),
            },
            blocks: shared(turns, request, &redactor),
            format: request.format,
        }
    }

    pub fn file_name(&self) -> String {
        format!("{}.{}", slug(&self.heading.title), self.format.extension())
    }

    pub fn preview(&self) -> ExportPreview {
        let mut preview = ExportPreview {
            text: String::new(),
            card: String::new(),
            note: None,
            refused: false,
            file_name: self.file_name(),
        };
        if self.format == ExportFormat::Markdown {
            preview.text = markdown::render(&self.heading, &self.blocks);
            return preview;
        }
        let (card, total) = self.card();
        preview.card = card;
        if total > card::MAX_LINES {
            preview.refused = self.format.is_image();
            preview.note = Some(if preview.refused {
                format!(
                    "{}. Choose fewer turns or the Story level.",
                    too_long(total)
                )
            } else {
                format!(
                    "The preview shows the first {} of {total} lines; the page holds them all.",
                    card::MAX_LINES
                )
            });
        }
        preview
    }

    /// The file's bytes; an image of more than `card::MAX_LINES` lines is refused.
    pub fn file(&self) -> AppResult<Vec<u8>> {
        match self.format {
            ExportFormat::Markdown => {
                Ok(markdown::render(&self.heading, &self.blocks).into_bytes())
            }
            ExportFormat::Html => Ok(html::render(&self.heading, &self.blocks).into_bytes()),
            ExportFormat::Svg | ExportFormat::Png => {
                let (svg, total) = self.card();
                if total > card::MAX_LINES {
                    return Err(AppError::Invalid(too_long(total)));
                }
                if self.format == ExportFormat::Png {
                    card::png(&svg)
                } else {
                    Ok(svg.into_bytes())
                }
            }
        }
    }

    fn card(&self) -> (String, usize) {
        card::svg(&self.heading, &self.blocks, card::MAX_LINES)
    }
}

fn too_long(total: usize) -> String {
    format!(
        "{total} lines is too long for an image (at most {})",
        card::MAX_LINES
    )
}

/// The blocks in the request's range that aren't hidden, cut to its level and redacted.
fn shared(turns: &[TurnBlock], request: &ExportRequest, redactor: &Redactor) -> Vec<TurnBlock> {
    turns
        .iter()
        .enumerate()
        .filter(|(index, _)| (request.first..=request.last).contains(index))
        .filter(|(index, _)| !request.hidden.contains(index))
        .map(|(_, block)| match block {
            TurnBlock::Turn(turn) => TurnBlock::Turn(shared_turn(turn, request, redactor)),
            compaction @ TurnBlock::Compaction { .. } => compaction.clone(),
        })
        .collect()
}

fn shared_turn(turn: &Turn, request: &ExportRequest, redactor: &Redactor) -> Turn {
    let with_results = request.level == DetailLevel::Full && !request.redaction.results;
    let steps = match request.level {
        DetailLevel::Story => Vec::new(),
        DetailLevel::Steps | DetailLevel::Full => turn
            .steps
            .iter()
            .map(|step| match step {
                TranscriptEntry::Tool {
                    name,
                    summary,
                    result,
                } => TranscriptEntry::Tool {
                    name: name.clone(),
                    summary: redactor.apply(summary),
                    result: if with_results {
                        redactor.apply(result)
                    } else {
                        String::new()
                    },
                },
                TranscriptEntry::Answer { text, time } => TranscriptEntry::Answer {
                    text: redactor.apply(text),
                    time: time.clone(),
                },
                other => other.clone(),
            })
            .collect(),
    };
    Turn {
        prompt: turn.prompt.as_deref().map(|prompt| redactor.apply(prompt)),
        time: turn.time.clone(),
        activity: turn.activity.clone(),
        steps,
        answer: turn.answer.as_deref().map(|answer| redactor.apply(answer)),
    }
}

/// `text` safe inside HTML and SVG text and attributes.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const MAX_SLUG_WORDS: usize = 8;

/// `Fix the flaky sync test!` reads `fix-the-flaky-sync-test`; `session` when nothing is left.
fn slug(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(MAX_SLUG_WORDS)
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "session".into()
    } else {
        words.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/alex";
    const HEAD: &str = "# Fix the flaky sync test\n\nNov 16, 2026 · claude-opus-5-5\n\n";

    pub(super) fn heading(title: &str, meta: &str) -> Heading {
        Heading {
            title: title.into(),
            meta: meta.into(),
        }
    }

    /// A turn that only holds `prompt`.
    pub(super) fn turn(prompt: &str) -> Turn {
        Turn {
            prompt: Some(prompt.into()),
            time: String::new(),
            activity: String::new(),
            steps: Vec::new(),
            answer: None,
        }
    }

    pub(super) fn tool(name: &str, summary: &str, result: &str) -> TranscriptEntry {
        TranscriptEntry::Tool {
            name: name.into(),
            summary: summary.into(),
            result: result.into(),
        }
    }

    pub(super) fn aside(text: &str) -> TranscriptEntry {
        TranscriptEntry::Answer {
            text: text.into(),
            time: String::new(),
        }
    }

    fn prompt_block(prompt: &str) -> TurnBlock {
        TurnBlock::Turn(turn(prompt))
    }

    fn compaction() -> TurnBlock {
        TurnBlock::Compaction {
            amount: "236k".into(),
        }
    }

    fn working_turn() -> TurnBlock {
        TurnBlock::Turn(Turn {
            activity: "Read 1 file".into(),
            steps: vec![tool("Read", "src/a.ts", "line1\nline2"), aside("Looking.")],
            answer: Some("Done.".into()),
            ..turn("Fix it.")
        })
    }

    /// One answer of `lines` lines, which a card shows as exactly that many lines.
    /// Turns of at most 60 answer rows (so none folds), `lines` card lines in all counting the blank line
    /// between turns; each row is named by its position, from 0.
    fn long_session(lines: usize) -> Vec<TurnBlock> {
        let mut blocks = Vec::new();
        let mut position = 0;
        while position < lines {
            let rows = (lines - position).min(60);
            let answer = (position..position + rows)
                .map(|index| format!("line {index}"))
                .collect::<Vec<_>>()
                .join("\n");
            blocks.push(TurnBlock::Turn(Turn {
                prompt: None,
                answer: Some(answer),
                ..turn("")
            }));
            position += rows + 1;
        }
        blocks
    }

    fn plain() -> Redaction {
        Redaction {
            home: false,
            results: false,
            secrets: false,
        }
    }

    fn request(format: ExportFormat, level: DetailLevel) -> ExportRequest {
        ExportRequest {
            id: "2a3b4c5d".into(),
            format,
            level,
            first: 0,
            last: usize::MAX,
            hidden: Vec::new(),
            redaction: plain(),
        }
    }

    fn export_of(turns: &[TurnBlock], request: &ExportRequest) -> Export {
        Export::new(
            &heading("Fix the flaky sync test", "Nov 16, 2026 · claude-opus-5-5"),
            turns,
            request,
            HOME,
        )
    }

    fn markdown_of(turns: &[TurnBlock], request: &ExportRequest) -> String {
        export_of(turns, request).preview().text
    }

    #[test]
    fn the_range_takes_the_blocks_from_first_to_last_including_both() {
        let turns = [
            prompt_block("p0"),
            prompt_block("p1"),
            compaction(),
            prompt_block("p3"),
            prompt_block("p4"),
        ];
        let request = ExportRequest {
            first: 1,
            last: 3,
            ..request(ExportFormat::Markdown, DetailLevel::Story)
        };

        assert_eq!(
            markdown_of(&turns, &request),
            format!("{HEAD}---\n\n> **❯** p1\n\n*Compacted at 236k*\n\n---\n\n> **❯** p3\n")
        );
    }

    #[test]
    fn hidden_blocks_inside_the_range_are_left_out() {
        let turns = [
            prompt_block("p0"),
            prompt_block("p1"),
            compaction(),
            prompt_block("p3"),
        ];
        let request = ExportRequest {
            hidden: vec![0, 2],
            ..request(ExportFormat::Markdown, DetailLevel::Story)
        };

        assert_eq!(
            markdown_of(&turns, &request),
            format!("{HEAD}---\n\n> **❯** p1\n\n---\n\n> **❯** p3\n")
        );
    }

    #[test]
    fn a_range_past_the_end_takes_what_there_is_and_an_empty_range_leaves_the_heading() {
        let turns = [prompt_block("p0")];
        let past = ExportRequest {
            first: 0,
            last: 50,
            ..request(ExportFormat::Markdown, DetailLevel::Story)
        };
        let empty = ExportRequest {
            first: 5,
            last: 9,
            ..request(ExportFormat::Markdown, DetailLevel::Story)
        };

        assert_eq!(
            markdown_of(&turns, &past),
            format!("{HEAD}---\n\n> **❯** p0\n")
        );
        assert_eq!(
            markdown_of(&turns, &empty),
            "# Fix the flaky sync test\n\nNov 16, 2026 · claude-opus-5-5\n"
        );
    }

    #[test]
    fn the_level_decides_which_steps_and_results_are_shared() {
        let head = format!("{HEAD}---\n\n> **❯** Fix it.\n\n*Read 1 file*\n\n");
        let steps = "- **Read** `src/a.ts`\n- Looking.\n\nDone.\n";
        let full = "- **Read** `src/a.ts`\n  ```\n  line1\n  line2\n  ```\n- Looking.\n\nDone.\n";
        for (level, results_redacted, tail) in [
            (DetailLevel::Story, false, "Done.\n"),
            (DetailLevel::Steps, false, steps),
            (DetailLevel::Full, false, full),
            (DetailLevel::Full, true, steps),
        ] {
            let request = ExportRequest {
                redaction: Redaction {
                    results: results_redacted,
                    ..plain()
                },
                ..request(ExportFormat::Markdown, level)
            };

            assert_eq!(
                markdown_of(&[working_turn()], &request),
                format!("{head}{tail}"),
                "{level:?} {results_redacted}"
            );
        }
    }

    #[test]
    fn redaction_reaches_the_heading_prompts_steps_results_and_answers() {
        let turns = [TurnBlock::Turn(Turn {
            steps: vec![
                tool("Bash", "cat /Users/alex/.env", "API_TOKEN=abc"),
                aside("ping bob@example.com"),
            ],
            answer: Some("Done at /Users/alex/app.".into()),
            ..turn("Mail alex@example.com from /Users/alex/app")
        })];
        let request = ExportRequest {
            redaction: Redaction {
                home: true,
                results: false,
                secrets: true,
            },
            ..request(ExportFormat::Markdown, DetailLevel::Full)
        };
        let export = Export::new(
            &heading("Fix /Users/alex/app", "Nov 16, 2026 · ops@example.com"),
            &turns,
            &request,
            HOME,
        );

        assert_eq!(
            export.preview().text,
            "# Fix ~/app\n\nNov 16, 2026 · [email]\n\n---\n\n> **❯** Mail [email] from ~/app\n\n\
             - **Bash** `cat ~/.env`\n  ```\n  API_TOKEN=[secret]\n  ```\n- ping [email]\n\n\
             Done at ~/app.\n"
        );
    }

    #[test]
    fn without_redaction_the_text_is_shared_as_it_is() {
        let turns = [TurnBlock::Turn(turn(
            "Mail alex@example.com from /Users/alex/app",
        ))];

        assert_eq!(
            markdown_of(&turns, &request(ExportFormat::Markdown, DetailLevel::Story)),
            format!("{HEAD}---\n\n> **❯** Mail alex@example.com from /Users/alex/app\n")
        );
    }

    #[test]
    fn the_file_name_is_the_title_as_a_lowercase_slug_of_at_most_eight_words() {
        for (title, expected) in [
            ("Fix the flaky sync test", "fix-the-flaky-sync-test.md"),
            (
                "Fix the flaky sync test, now! Please do it today ok",
                "fix-the-flaky-sync-test-now-please-do.md",
            ),
            ("  Rename `export` -- v2  ", "rename-export-v2.md"),
            ("", "session.md"),
            ("!!! ???", "session.md"),
        ] {
            let export = Export::new(
                &heading(title, ""),
                &[],
                &request(ExportFormat::Markdown, DetailLevel::Story),
                HOME,
            );

            assert_eq!(export.file_name(), expected, "{title:?}");
        }
    }

    #[test]
    fn the_file_name_takes_the_extension_of_the_format() {
        for (format, expected) in [
            (ExportFormat::Markdown, "fix-it.md"),
            (ExportFormat::Html, "fix-it.html"),
            (ExportFormat::Svg, "fix-it.svg"),
            (ExportFormat::Png, "fix-it.png"),
        ] {
            let export = Export::new(
                &heading("Fix it", ""),
                &[],
                &request(format, DetailLevel::Story),
                HOME,
            );

            assert_eq!(export.file_name(), expected, "{format:?}");
            assert_eq!(export.preview().file_name, expected, "{format:?}");
        }
    }

    #[test]
    fn the_file_name_follows_the_redacted_title() {
        let request = ExportRequest {
            redaction: Redaction {
                secrets: true,
                ..plain()
            },
            ..request(ExportFormat::Markdown, DetailLevel::Story)
        };
        let export = Export::new(&heading("Mail alex@example.com", ""), &[], &request, HOME);

        assert_eq!(export.file_name(), "mail-email.md");
    }

    #[test]
    fn a_markdown_preview_holds_the_text_that_is_saved_and_no_card() {
        let export = export_of(
            &[working_turn()],
            &request(ExportFormat::Markdown, DetailLevel::Full),
        );

        let preview = export.preview();

        assert_eq!(preview.card, "");
        assert_eq!(preview.note, None);
        assert!(!preview.refused);
        assert_eq!(preview.file_name, "fix-the-flaky-sync-test.md");
        assert_eq!(export.file().unwrap(), preview.text.into_bytes());
    }

    #[test]
    fn a_card_preview_holds_an_svg_and_no_text_for_the_page_and_the_images() {
        for format in [ExportFormat::Html, ExportFormat::Svg, ExportFormat::Png] {
            let preview =
                export_of(&[working_turn()], &request(format, DetailLevel::Full)).preview();

            assert_eq!(preview.text, "", "{format:?}");
            assert!(preview.card.starts_with("<svg"), "{format:?}");
            assert_eq!(preview.note, None, "{format:?}");
            assert!(!preview.refused, "{format:?}");
        }
    }

    #[test]
    fn a_range_of_exactly_the_line_limit_fits_every_format() {
        for format in [ExportFormat::Html, ExportFormat::Svg] {
            let export = export_of(&long_session(160), &request(format, DetailLevel::Story));

            let preview = export.preview();

            assert_eq!(preview.note, None, "{format:?}");
            assert!(!preview.refused, "{format:?}");
            assert!(export.file().is_ok(), "{format:?}");
        }
    }

    #[test]
    fn a_range_over_the_line_limit_shows_the_first_lines_of_a_page_and_refuses_images() {
        let html = export_of(
            &long_session(161),
            &request(ExportFormat::Html, DetailLevel::Story),
        )
        .preview();
        let svg = export_of(
            &long_session(161),
            &request(ExportFormat::Svg, DetailLevel::Story),
        )
        .preview();
        let png = export_of(
            &long_session(161),
            &request(ExportFormat::Png, DetailLevel::Story),
        )
        .preview();

        assert_eq!(
            html.note.as_deref(),
            Some("The preview shows the first 160 of 161 lines; the page holds them all.")
        );
        assert!(!html.refused);
        let too_long = "161 lines is too long for an image (at most 160). Choose fewer turns or the Story level.";
        assert_eq!(svg.note.as_deref(), Some(too_long));
        assert!(svg.refused);
        assert_eq!(png.note.as_deref(), Some(too_long));
        assert!(png.refused);
        for card in [&html.card, &svg.card] {
            assert!(card.contains("line 159</text>"));
            assert!(!card.contains("line 160</text>"));
        }
    }

    #[test]
    fn a_long_range_is_saved_as_a_page_but_refused_as_an_image() {
        let page = export_of(
            &long_session(200),
            &request(ExportFormat::Html, DetailLevel::Story),
        );
        let svg = export_of(
            &long_session(200),
            &request(ExportFormat::Svg, DetailLevel::Story),
        );
        let png = export_of(
            &long_session(200),
            &request(ExportFormat::Png, DetailLevel::Story),
        );

        let html = String::from_utf8(page.file().unwrap()).unwrap();

        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("line 199"));
        assert!(matches!(svg.file(), Err(AppError::Invalid(_))));
        assert!(matches!(png.file(), Err(AppError::Invalid(_))));
    }

    #[test]
    fn an_svg_file_is_the_card() {
        let export = export_of(
            &[working_turn()],
            &request(ExportFormat::Svg, DetailLevel::Story),
        );

        assert_eq!(export.file().unwrap(), export.preview().card.into_bytes());
    }

    #[test]
    #[ignore = "loads the system fonts"]
    fn a_png_file_starts_with_the_png_signature() {
        let export = export_of(
            &[working_turn()],
            &request(ExportFormat::Png, DetailLevel::Story),
        );

        let bytes = export.file().unwrap();

        assert_eq!(&bytes[..4], b"\x89PNG");
    }
}
