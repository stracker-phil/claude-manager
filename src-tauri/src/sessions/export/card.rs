//! A shared session as a console card: an SVG of fixed-width lines, and that SVG drawn as a PNG.

use std::sync::{Arc, OnceLock};

use resvg::{tiny_skia, usvg};

use super::text::{ANSWER_FOLD, plain_folded, plain_prompt};
use super::{Heading, escape};
use crate::error::{AppError, AppResult};
use crate::sessions::transcript::TranscriptEntry;
use crate::sessions::turns::{Turn, TurnBlock};

const ANSWER_MARK: &str = "⏺";
const ACTIVITY_MARK: &str = "⎿";

/// Characters per line after the mark.
const COLUMNS: usize = 92;
/// An image stops being readable beyond this; longer ranges are refused for SVG and PNG.
pub const MAX_LINES: usize = 160;
/// Lines of a tool's result a card shows.
const RESULT_LINES: usize = 8;

const FONT_SIZE: f32 = 13.0;
/// Menlo's advance width at `FONT_SIZE`.
const CHAR_WIDTH: f32 = 7.83;
const LINE_HEIGHT: f32 = 20.0;
const PAD: f32 = 22.0;
const BAR_HEIGHT: f32 = 36.0;
/// Where the title starts, after the three dots.
const TITLE_X: f32 = 76.0;
/// The mark and the space after it.
const MARK_COLUMNS: usize = 2;
/// The PNG is drawn at twice the SVG's size, for sharp text on Retina screens.
const PNG_SCALE: f32 = 2.0;

/// The card's look. Its own palette: the image is seen outside the app.
const STYLE: &str = "text{font-family:Menlo,'SF Mono',ui-monospace,monospace;font-size:13px}\
.plain{fill:#e6e6e3}.muted{fill:#8b929b}.prompt{fill:#4fd1a5;font-weight:bold}.accent{fill:#f0a35c}\
.title{fill:#e6e6e3;font-weight:bold}";
const CARD_FILL: &str = "#1b1d21";
const BAR_FILL: &str = "#24272c";
const DOT_FILL: &str = "#3a3f47";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Plain,
    Muted,
    Prompt,
    Accent,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Plain => "plain",
            Tone::Muted => "muted",
            Tone::Prompt => "prompt",
            Tone::Accent => "accent",
        }
    }
}

#[derive(Debug, PartialEq)]
struct Line {
    mark: (&'static str, Tone),
    text: String,
    tone: Tone,
}

/// The card's SVG with at most `max_lines` lines, and how many lines the whole range takes.
pub fn svg(heading: &Heading, blocks: &[TurnBlock], max_lines: usize) -> (String, usize) {
    let lines = lines(blocks);
    let total = lines.len();
    let shown = &lines[..total.min(max_lines)];
    let width = PAD * 2.0 + (MARK_COLUMNS + COLUMNS) as f32 * CHAR_WIDTH;
    let height = BAR_HEIGHT + PAD + shown.len() as f32 * LINE_HEIGHT + PAD;
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.0}\" height=\"{height:.0}\" \
         viewBox=\"0 0 {width:.0} {height:.0}\">\n<style>{STYLE}</style>\n\
         <rect width=\"{width:.0}\" height=\"{height:.0}\" rx=\"10\" fill=\"{CARD_FILL}\"/>\n{}{}</svg>\n",
        chrome(width, heading),
        body_rows(shown),
    );
    (svg, total)
}

/// The title bar: its three dots, the title and the meta on the right.
fn chrome(width: f32, heading: &Heading) -> String {
    let baseline = BAR_HEIGHT / 2.0 + FONT_SIZE * 0.35;
    let mut chrome = format!(
        "<path d=\"M0 10a10 10 0 0 1 10-10h{inner:.0}a10 10 0 0 1 10 10v{bar_rest:.0}h-{width:.0}z\" fill=\"{BAR_FILL}\"/>\n",
        inner = width - 20.0,
        bar_rest = BAR_HEIGHT - 10.0,
    );
    for x in [18.0, 36.0, 54.0] {
        chrome.push_str(&format!(
            "<circle cx=\"{x}\" cy=\"{}\" r=\"5.5\" fill=\"{DOT_FILL}\"/>\n",
            BAR_HEIGHT / 2.0
        ));
    }
    let title_columns = COLUMNS.saturating_sub(heading.meta.chars().count() + 4);
    chrome.push_str(&format!(
        "<text x=\"{TITLE_X}\" y=\"{baseline:.1}\" class=\"title\">{}</text>\n",
        escape(&clipped(&heading.title, title_columns))
    ));
    if !heading.meta.is_empty() {
        chrome.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{baseline:.1}\" class=\"muted\" text-anchor=\"end\">{}</text>\n",
            width - PAD,
            escape(&heading.meta)
        ));
    }
    chrome
}

/// One `<text>` for each line's mark and one for its text; blank lines take their row and draw nothing.
fn body_rows(shown: &[Line]) -> String {
    let mut rows = String::new();
    for (index, line) in shown.iter().enumerate() {
        let y = BAR_HEIGHT + PAD + index as f32 * LINE_HEIGHT + FONT_SIZE;
        let (mark, mark_tone) = line.mark;
        rows.push_str(&mark_svg(mark, mark_tone, y));
        if !line.text.trim().is_empty() {
            rows.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{y:.1}\" class=\"{}\" xml:space=\"preserve\">{}</text>\n",
                PAD + MARK_COLUMNS as f32 * CHAR_WIDTH,
                line.tone.class(),
                escape(&line.text)
            ));
        }
    }
    rows
}

/// A line's mark at baseline `y`. Menlo has no `⏺` or `⎿` and the PNG renderer picks no other font for them, so
/// those two are drawn as shapes.
fn mark_svg(mark: &str, tone: Tone, y: f32) -> String {
    let class = tone.class();
    let middle = y - FONT_SIZE * 0.35;
    match mark {
        "" => String::new(),
        ANSWER_MARK => format!(
            "<circle cx=\"{:.1}\" cy=\"{middle:.1}\" r=\"3.5\" class=\"{class}\"/>\n",
            PAD + CHAR_WIDTH / 2.0
        ),
        ACTIVITY_MARK => format!(
            "<path d=\"M{x:.1} {top:.1}h1.3v7.5h5.5v1.3h-6.8z\" class=\"{class}\"/>\n",
            x = PAD + 1.0,
            top = y - FONT_SIZE * 0.85
        ),
        text => format!("<text x=\"{PAD}\" y=\"{y:.1}\" class=\"{class}\">{text}</text>\n"),
    }
}

/// The card as a PNG, drawn with the Mac's installed fonts.
pub fn png(svg: &str) -> AppResult<Vec<u8>> {
    let failed = |what: &str| AppError::Internal(format!("Couldn't draw the image: {what}"));
    let options = usvg::Options {
        fontdb: system_fonts(),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| failed(&e.to_string()))?;
    let size = tree
        .size()
        .to_int_size()
        .scale_by(PNG_SCALE)
        .ok_or_else(|| failed("it has no size"))?;
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| failed("it is too large"))?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(PNG_SCALE, PNG_SCALE),
        &mut pixmap.as_mut(),
    );
    pixmap.encode_png().map_err(|e| failed(&e.to_string()))
}

/// Loaded once: reading every installed font takes a moment.
fn system_fonts() -> Arc<usvg::fontdb::Database> {
    static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = usvg::fontdb::Database::new();
            fonts.load_system_fonts();
            Arc::new(fonts)
        })
        .clone()
}

fn lines(blocks: &[TurnBlock]) -> Vec<Line> {
    let mut lines = Vec::new();
    for block in blocks {
        if !lines.is_empty() {
            lines.push(blank());
        }
        match block {
            TurnBlock::Turn(turn) => turn_lines(turn, &mut lines),
            TurnBlock::Compaction { amount } => lines.push(compaction_line(amount)),
        }
    }
    lines
}

/// A rule across the card with the compaction in its middle.
fn compaction_line(amount: &str) -> Line {
    let label = if amount.is_empty() {
        " Compacted ".to_string()
    } else {
        format!(" Compacted at {amount} ")
    };
    let side = (COLUMNS.saturating_sub(label.chars().count())) / 2;
    Line {
        mark: ("", Tone::Muted),
        text: format!("{}{label}{}", "─".repeat(side), "─".repeat(side)),
        tone: Tone::Muted,
    }
}

fn turn_lines(turn: &Turn, lines: &mut Vec<Line>) {
    if let Some(prompt) = &turn.prompt {
        push(
            lines,
            ("❯", Tone::Prompt),
            &plain_prompt(prompt),
            Tone::Prompt,
        );
    }
    if !turn.activity.is_empty() {
        push(
            lines,
            (ACTIVITY_MARK, Tone::Muted),
            &turn.activity,
            Tone::Muted,
        );
    }
    for step in &turn.steps {
        match step {
            TranscriptEntry::Tool {
                name,
                summary,
                result,
            } => tool_lines(name, summary, result, lines),
            TranscriptEntry::Answer { text, .. } => push(
                lines,
                (ANSWER_MARK, Tone::Muted),
                &plain_folded(text, ANSWER_FOLD),
                Tone::Muted,
            ),
            _ => {}
        }
    }
    if let Some(answer) = &turn.answer {
        push(
            lines,
            (ANSWER_MARK, Tone::Accent),
            &plain_folded(answer, ANSWER_FOLD),
            Tone::Plain,
        );
    }
}

/// `Name(summary)`, then the start of what came back, indented.
fn tool_lines(name: &str, summary: &str, result: &str, lines: &mut Vec<Line>) {
    let call = if summary.is_empty() {
        name.to_string()
    } else {
        format!("{name}({summary})")
    };
    push(lines, (ANSWER_MARK, Tone::Accent), &call, Tone::Plain);
    if !result.is_empty() {
        push(
            lines,
            ("", Tone::Muted),
            &indented(&result_preview(result)),
            Tone::Muted,
        );
    }
}

/// The first `RESULT_LINES` lines of `result`, and `…` when there are more.
fn result_preview(result: &str) -> Vec<&str> {
    let mut all = result.lines();
    let mut shown: Vec<&str> = all.by_ref().take(RESULT_LINES).collect();
    if all.next().is_some() {
        shown.push("…");
    }
    shown
}

fn indented(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn blank() -> Line {
    Line {
        mark: ("", Tone::Plain),
        text: String::new(),
        tone: Tone::Plain,
    }
}

/// `text` wrapped to the card's width; the mark goes on its first line only.
fn push(lines: &mut Vec<Line>, mark: (&'static str, Tone), text: &str, tone: Tone) {
    for (index, row) in wrapped(text.trim_end()).into_iter().enumerate() {
        lines.push(Line {
            mark: if index == 0 { mark } else { ("", mark.1) },
            text: row,
            tone,
        });
    }
}

/// A deeper indent is cut here: one as wide as the card would leave no room for the words.
const MAX_INDENT: usize = COLUMNS / 2;

/// Each line of `text` broken at spaces to fit `COLUMNS`; a word longer than a line is split.
fn wrapped(text: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for source in text.split('\n') {
        let source = source.trim_end();
        if source.is_empty() {
            rows.push(String::new());
            continue;
        }
        let indent: String = source
            .chars()
            .take_while(|c| *c == ' ')
            .take(MAX_INDENT)
            .collect();
        let mut row = indent.clone();
        for word in source.split(' ').filter(|word| !word.is_empty()) {
            let mut word: Vec<char> = word.chars().collect();
            let fits = row.chars().count() + usize::from(has_words(&row, &indent)) + word.len();
            if has_words(&row, &indent) && fits > COLUMNS {
                rows.push(std::mem::replace(&mut row, indent.clone()));
            }
            while indent.len() + word.len() > COLUMNS {
                let free = COLUMNS.saturating_sub(row.chars().count());
                // At least one character per row, so the word always gets shorter.
                let room = free.clamp(1, word.len());
                row.extend(word.drain(..room));
                rows.push(std::mem::replace(&mut row, indent.clone()));
            }
            if has_words(&row, &indent) {
                row.push(' ');
            }
            row.extend(word);
        }
        rows.push(row);
    }
    rows
}

/// The row holds more than its indent.
fn has_words(row: &str, indent: &str) -> bool {
    row.len() > indent.len()
}

fn clipped(text: &str, columns: usize) -> String {
    if text.chars().count() <= columns {
        return text.into();
    }
    let kept: String = text.chars().take(columns.saturating_sub(1)).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::export::tests::{aside, heading, tool, turn};

    fn card_of(turn: Turn) -> (String, usize) {
        svg(&heading("Fix it", ""), &[TurnBlock::Turn(turn)], MAX_LINES)
    }

    /// The text of every body line that has any, in order.
    fn body(svg: &str) -> Vec<String> {
        svg.split("xml:space=\"preserve\">")
            .skip(1)
            .map(|rest| rest.split("</text>").next().unwrap().to_string())
            .collect()
    }

    fn answer_of(text: &str) -> Turn {
        Turn {
            prompt: None,
            answer: Some(text.into()),
            ..turn("")
        }
    }

    #[test]
    fn a_long_answer_wraps_at_92_columns_between_words() {
        let words = vec!["abcdefghij"; 20].join(" ");
        let eight = vec!["abcdefghij"; 8].join(" ");
        let four = vec!["abcdefghij"; 4].join(" ");

        let (svg, total) = card_of(answer_of(&words));

        assert_eq!(body(&svg), [eight.clone(), eight, four]);
        assert_eq!(total, 3);
    }

    #[test]
    fn a_word_longer_than_a_line_is_split() {
        let (svg, total) = card_of(answer_of(&"a".repeat(200)));

        assert_eq!(body(&svg), ["a".repeat(92), "a".repeat(92), "a".repeat(16)]);
        assert_eq!(total, 3);
    }

    #[test]
    fn a_line_indented_as_wide_as_the_card_still_wraps_into_rows_that_fit() {
        for indent in [92, 100, 200] {
            for word in ["wordy".to_string(), "abcdefghij".repeat(10)] {
                let rows = wrapped(&format!("{}{word}", " ".repeat(indent)));

                for row in &rows {
                    assert!(row.chars().count() <= COLUMNS, "{indent} {word}: {row:?}");
                }
                let letters: String = rows.concat().chars().filter(|c| *c != ' ').collect();
                assert_eq!(letters, word, "{indent}");
            }
        }
    }

    #[test]
    fn an_indented_line_wraps_with_its_indent_on_every_row() {
        let words = vec!["abcdefghij"; 20].join(" ");
        let eight = vec!["abcdefghij"; 8].join(" ");
        let four = vec!["abcdefghij"; 4].join(" ");

        assert_eq!(
            wrapped(&format!("  {words}")),
            [
                format!("  {eight}"),
                format!("  {eight}"),
                format!("  {four}")
            ]
        );
        assert_eq!(wrapped("    indented text"), ["    indented text"]);
    }

    #[test]
    fn lines_of_an_answer_stay_lines_and_blank_lines_take_a_row_without_text() {
        let (svg, total) = card_of(answer_of("one\n\ntwo"));

        assert_eq!(body(&svg), ["one", "two"]);
        assert_eq!(total, 3);
    }

    #[test]
    fn the_prompt_mark_sits_on_the_first_line_of_a_prompt_only() {
        let (svg, total) = card_of(turn(&vec!["abcdefghij"; 20].join(" ")));

        assert_eq!(svg.matches(">❯</text>").count(), 1);
        assert_eq!(total, 3);
    }

    #[test]
    fn marks_tell_the_prompt_the_activity_the_calls_and_the_answers_apart() {
        let (svg, _) = card_of(Turn {
            activity: "Read 1 file".into(),
            steps: vec![tool("Read", "a.ts", ""), aside("Looking.")],
            answer: Some("Done.".into()),
            ..turn("Fix it.")
        });

        assert_eq!(svg.matches(">❯</text>").count(), 1);
        assert_eq!(
            svg.matches("h1.3v7.5h5.5v1.3h-6.8z\" class=\"muted\"/>")
                .count(),
            1
        );
        assert_eq!(svg.matches("r=\"3.5\" class=\"accent\"/>").count(), 2);
        assert_eq!(svg.matches("r=\"3.5\" class=\"muted\"/>").count(), 1);
        assert_eq!(svg.matches("⎿").count() + svg.matches("⏺").count(), 0);
        assert_eq!(
            body(&svg),
            ["Fix it.", "Read 1 file", "Read(a.ts)", "Looking.", "Done."]
        );
    }

    #[test]
    fn a_result_shows_its_first_8_lines_and_an_ellipsis_for_the_rest() {
        let twelve = (1..=12)
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let eight = (1..=8)
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n");
        let steps = |result: &str| Turn {
            steps: vec![tool("Bash", "ls", result)],
            ..turn("Go.")
        };

        let (long, long_total) = card_of(steps(&twelve));
        let (exact, exact_total) = card_of(steps(&eight));

        assert_eq!(
            body(&long)[2..],
            [
                "  r1", "  r2", "  r3", "  r4", "  r5", "  r6", "  r7", "  r8", "  …"
            ]
        );
        assert_eq!(long_total, 11);
        assert_eq!(
            body(&exact)[2..],
            [
                "  r1", "  r2", "  r3", "  r4", "  r5", "  r6", "  r7", "  r8"
            ]
        );
        assert_eq!(exact_total, 10);
    }

    #[test]
    fn blocks_are_separated_by_a_blank_line_that_counts() {
        let blocks = [TurnBlock::Turn(turn("one")), TurnBlock::Turn(turn("two"))];

        let (svg, total) = svg_of(&blocks, MAX_LINES);

        assert_eq!(body(&svg), ["one", "two"]);
        assert_eq!(total, 3);
    }

    fn svg_of(blocks: &[TurnBlock], max_lines: usize) -> (String, usize) {
        svg(&heading("Fix it", ""), blocks, max_lines)
    }

    #[test]
    fn only_max_lines_are_drawn_while_the_total_is_still_reported() {
        let blocks = [
            TurnBlock::Turn(turn("one")),
            TurnBlock::Turn(turn("two")),
            TurnBlock::Turn(turn("three")),
        ];

        let (svg, total) = svg_of(&blocks, 3);

        assert_eq!(body(&svg), ["one", "two"]);
        assert_eq!(total, 5);
    }

    #[test]
    fn a_compaction_is_a_centered_rule_with_its_label() {
        let (svg, total) = svg_of(
            &[TurnBlock::Compaction {
                amount: "236k".into(),
            }],
            MAX_LINES,
        );

        assert_eq!(
            body(&svg),
            [format!(
                "{} Compacted at 236k {}",
                "─".repeat(36),
                "─".repeat(36)
            )]
        );
        assert_eq!(total, 1);
    }

    #[test]
    fn a_title_too_long_for_the_bar_is_clipped_with_an_ellipsis() {
        let long = "a".repeat(100);

        let (clipped, _) = svg(&heading(&long, "m"), &[], MAX_LINES);
        let (short, _) = svg(&heading("Fix it", "m"), &[], MAX_LINES);

        assert!(
            clipped.contains(&format!("class=\"title\">{}…</text>", "a".repeat(86))),
            "{clipped}"
        );
        assert!(short.contains("class=\"title\">Fix it</text>"));
    }

    #[test]
    fn the_meta_sits_at_the_right_of_the_bar_when_there_is_one() {
        let (with, _) = svg(&heading("Fix it", "Nov 16, 2026"), &[], MAX_LINES);
        let (without, _) = svg(&heading("Fix it", ""), &[], MAX_LINES);

        assert!(with.contains("text-anchor=\"end\">Nov 16, 2026</text>"));
        assert!(!without.contains("text-anchor"));
    }

    #[test]
    fn text_is_escaped() {
        let (svg, _) = svg(
            &heading("A & B", ""),
            &[TurnBlock::Turn(answer_of("<b>\"x\" & y</b>"))],
            MAX_LINES,
        );

        assert!(svg.contains("class=\"title\">A &amp; B</text>"));
        assert_eq!(body(&svg), ["&lt;b&gt;&quot;x&quot; &amp; y&lt;/b&gt;"]);
    }

    fn numbered(prefix: &str, range: std::ops::RangeInclusive<usize>) -> Vec<String> {
        range.map(|n| format!("{prefix}{n}")).collect()
    }

    #[test]
    fn a_paste_in_a_prompt_is_one_line_naming_it() {
        let (svg, total) = card_of(turn(
            "Look:\n<pasted_content id=\"1\">\nl1\nl2\nl3\n</pasted_content>",
        ));

        assert_eq!(body(&svg), ["Look:", "[Pasted text · 3 lines]"]);
        assert_eq!(total, 2);
    }

    #[test]
    fn a_paste_closed_with_the_id_repeated_is_one_line_and_the_text_after_it_stays() {
        let (svg, total) = card_of(turn(
            "Look:\n<pasted_content id=\"6aab\">\nl1\nl2\n</pasted_content id=\"6aab\">\nThanks",
        ));

        assert_eq!(body(&svg), ["Look:", "[Pasted text · 2 lines]", "Thanks"]);
        assert_eq!(total, 3);
    }

    #[test]
    fn a_long_prompt_shows_its_first_10_rows_and_counts_the_rest() {
        let (svg, total) = card_of(turn(&numbered("p", 1..=12).join("\n")));

        let mut expected = numbered("p", 1..=10);
        expected.push("⋯ 2 more lines".into());
        assert_eq!(body(&svg), expected);
        assert_eq!(total, 11);
    }

    #[test]
    fn a_long_answer_keeps_30_rows_at_each_end_around_a_count_of_the_rest() {
        let (svg, total) = card_of(answer_of(&numbered("a", 1..=100).join("\n")));

        let mut expected = numbered("a", 1..=30);
        expected.push("⋯ 40 more lines".into());
        expected.extend(numbered("a", 71..=100));
        assert_eq!(body(&svg), expected);
        assert_eq!(total, 61);
    }

    #[test]
    fn a_long_aside_is_folded_like_an_answer() {
        let (svg, total) = card_of(Turn {
            prompt: None,
            steps: vec![aside(&numbered("a", 1..=70).join("\n"))],
            ..turn("")
        });

        assert!(body(&svg).contains(&"⋯ 10 more lines".to_string()));
        assert_eq!(total, 61);
    }

    #[test]
    fn an_answer_under_70_rows_is_shown_whole() {
        let (svg, total) = card_of(answer_of(&numbered("a", 1..=69).join("\n")));

        assert_eq!(body(&svg), numbered("a", 1..=69));
        assert_eq!(total, 69);
    }

    #[test]
    fn the_card_is_an_svg_document_that_ends_with_a_newline() {
        let (svg, _) = card_of(answer_of("Done."));

        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(svg.ends_with("</svg>\n"));
    }
}
