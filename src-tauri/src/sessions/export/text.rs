//! Text shapes every format shares: the pasted parts of a prompt, and long texts folded to their start and end.

use std::ops::Range;

const PASTE_OPEN: &str = "<pasted_content";
/// The closing tag repeats the paste's id: `</pasted_content id="…">`.
const PASTE_CLOSE: &str = "</pasted_content";

#[derive(Debug, PartialEq)]
pub enum Piece<'a> {
    Text(&'a str),
    Pasted(&'a str),
}

/// `prompt` split at the `<pasted_content …>…</pasted_content …>` parts that wrap pasted text. Each paste stands on
/// its own, so the text facing it loses its blank edge; a tag that isn't closed stays text.
pub fn pieces(prompt: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = prompt;
    while let Some((before, pasted, after)) = next_paste(rest) {
        pieces.push(Piece::Text(before));
        pieces.push(Piece::Pasted(pasted.trim_matches('\n')));
        rest = after;
    }
    pieces.push(Piece::Text(rest));
    if pieces.len() == 1 {
        return pieces;
    }

    let last = pieces.len() - 1;
    let mut trimmed = Vec::with_capacity(pieces.len());
    for (index, piece) in pieces.into_iter().enumerate() {
        match piece {
            Piece::Text(mut text) => {
                if index > 0 {
                    text = text.trim_start();
                }
                if index < last {
                    text = text.trim_end();
                }
                if !text.is_empty() {
                    trimmed.push(Piece::Text(text));
                }
            }
            pasted => trimmed.push(pasted),
        }
    }
    trimmed
}

/// The text before the first closed paste, the paste's content and the text after it.
fn next_paste(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.find(PASTE_OPEN)?;
    let tag = &text[start..];
    let content = &tag[tag.find('>')? + 1..];
    let end = content.find(PASTE_CLOSE)?;
    let close = &content[end..];
    Some((
        &text[..start],
        &content[..end],
        &close[close.find('>')? + 1..],
    ))
}

/// `Pasted text · 42 lines`.
pub fn paste_label(pasted: &str) -> String {
    format!(
        "Pasted text · {}",
        lines_label(pasted.lines().count().max(1))
    )
}

/// `1 line`, `12 lines`.
pub fn lines_label(count: usize) -> String {
    if count == 1 {
        "1 line".into()
    } else {
        format!("{count} lines")
    }
}

/// How much of a long text stays in view: its first `head` and last `tail` rows, once at least `min_hidden`
/// rows would go.
#[derive(Debug, Clone, Copy)]
pub struct Fold {
    pub head: usize,
    pub tail: usize,
    pub min_hidden: usize,
}

/// A prompt's first ten rows, a paste counting as one.
pub const PROMPT_FOLD: Fold = Fold {
    head: 10,
    tail: 0,
    min_hidden: 1,
};
/// An answer's first and last 30 lines.
pub const ANSWER_FOLD: Fold = Fold {
    head: 30,
    tail: 30,
    min_hidden: 10,
};
/// A tool result's first 10 and last 5 lines.
pub const RESULT_FOLD: Fold = Fold {
    head: 10,
    tail: 5,
    min_hidden: 5,
};

impl Fold {
    /// The rows of `len` that go behind a "show more", or none when the text is short enough.
    pub fn hidden(self, len: usize) -> Option<Range<usize>> {
        (len >= self.head + self.tail + self.min_hidden).then(|| self.head..len - self.tail)
    }
}

/// `prompt` as plain text for the card: each paste as one line naming it, and folded to its first rows.
pub fn plain_prompt(prompt: &str) -> String {
    let rows: Vec<String> = pieces(prompt)
        .into_iter()
        .flat_map(|piece| match piece {
            Piece::Text(text) => rows_of(text),
            Piece::Pasted(pasted) => vec![format!("[{}]", paste_label(pasted))],
        })
        .collect();
    fold_rows(rows, PROMPT_FOLD)
}

/// `text` with its hidden rows replaced by one line saying how many there are.
pub fn plain_folded(text: &str, fold: Fold) -> String {
    fold_rows(rows_of(text), fold)
}

fn rows_of(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_string).collect()
}

fn fold_rows(mut rows: Vec<String>, fold: Fold) -> String {
    if let Some(hidden) = fold.hidden(rows.len()) {
        let count = hidden.len();
        let marker = format!("⋯ {count} more line{}", if count == 1 { "" } else { "s" });
        rows.splice(hidden, [marker]);
    }
    rows.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: &str = "<pasted_content id=\"1\">";

    fn rows(count: usize) -> String {
        (1..=count)
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_prompt_without_a_paste_is_one_text_piece() {
        assert_eq!(pieces("Fix the test."), [Piece::Text("Fix the test.")]);
        assert_eq!(pieces(""), [Piece::Text("")]);
        assert_eq!(pieces("  indented\n"), [Piece::Text("  indented\n")]);
    }

    #[test]
    fn a_paste_splits_the_prompt_and_loses_its_surrounding_newlines() {
        let prompt = format!("Look:\n{OPEN}\nline a\nline b\n</pasted_content>\nThanks");

        assert_eq!(
            pieces(&prompt),
            [
                Piece::Text("Look:"),
                Piece::Pasted("line a\nline b"),
                Piece::Text("Thanks")
            ]
        );
    }

    #[test]
    fn a_prompt_that_is_only_a_paste_has_no_empty_text_pieces() {
        let prompt = format!("{OPEN}x</pasted_content>");

        assert_eq!(pieces(&prompt), [Piece::Pasted("x")]);
    }

    #[test]
    fn whitespace_between_two_pastes_is_dropped() {
        let prompt = format!("a {OPEN}x</pasted_content> {OPEN}y</pasted_content> b");

        assert_eq!(
            pieces(&prompt),
            [
                Piece::Text("a"),
                Piece::Pasted("x"),
                Piece::Pasted("y"),
                Piece::Text("b")
            ]
        );
    }

    #[test]
    fn a_paste_tag_that_is_never_closed_stays_text() {
        let unclosed = format!("see {OPEN}oops");
        let no_end_of_tag = "see <pasted_content id=\"1\"";

        assert_eq!(pieces(&unclosed), [Piece::Text(unclosed.as_str())]);
        assert_eq!(pieces(no_end_of_tag), [Piece::Text(no_end_of_tag)]);
    }

    #[test]
    fn a_closing_tag_that_repeats_the_id_closes_the_paste() {
        let prompt = format!("Look:\n{OPEN}\nl1\nl2\n</pasted_content id=\"6aab\">\nThanks");

        assert_eq!(
            pieces(&prompt),
            [
                Piece::Text("Look:"),
                Piece::Pasted("l1\nl2"),
                Piece::Text("Thanks")
            ]
        );
        assert_eq!(
            plain_prompt(&prompt),
            "Look:\n[Pasted text · 2 lines]\nThanks"
        );
    }

    #[test]
    fn a_closing_tag_without_its_end_does_not_close_the_paste() {
        let prompt = format!("{OPEN}x</pasted_content id=\"6aab\"");

        assert_eq!(pieces(&prompt), [Piece::Text(prompt.as_str())]);
    }

    #[test]
    fn a_paste_is_labelled_with_its_line_count() {
        for (pasted, expected) in [
            ("a\nb\nc", "Pasted text · 3 lines"),
            ("one", "Pasted text · 1 line"),
            ("", "Pasted text · 1 line"),
        ] {
            assert_eq!(paste_label(pasted), expected, "{pasted:?}");
        }
    }

    #[test]
    fn line_counts_are_singular_only_for_one() {
        for (count, expected) in [
            (0, "0 lines"),
            (1, "1 line"),
            (2, "2 lines"),
            (12, "12 lines"),
        ] {
            assert_eq!(lines_label(count), expected, "{count}");
        }
    }

    #[test]
    fn each_fold_hides_the_middle_only_once_enough_rows_would_go() {
        for (fold, len, expected) in [
            (PROMPT_FOLD, 0, None),
            (PROMPT_FOLD, 10, None),
            (PROMPT_FOLD, 11, Some(10..11)),
            (PROMPT_FOLD, 50, Some(10..50)),
            (ANSWER_FOLD, 69, None),
            (ANSWER_FOLD, 70, Some(30..40)),
            (ANSWER_FOLD, 100, Some(30..70)),
            (RESULT_FOLD, 19, None),
            (RESULT_FOLD, 20, Some(10..15)),
        ] {
            assert_eq!(fold.hidden(len), expected, "{fold:?} {len}");
        }
    }

    #[test]
    fn a_paste_in_a_card_prompt_is_one_line_naming_it() {
        let prompt = format!("Look:\n{OPEN}\nl1\nl2\nl3\n</pasted_content>\nThanks");

        assert_eq!(
            plain_prompt(&prompt),
            "Look:\n[Pasted text · 3 lines]\nThanks"
        );
    }

    #[test]
    fn a_card_prompt_shows_its_first_ten_rows_and_counts_the_rest() {
        assert_eq!(plain_prompt(&rows(10)), rows(10));
        assert_eq!(
            plain_prompt(&rows(11)),
            format!("{}\n⋯ 1 more line", rows(10))
        );
        assert_eq!(
            plain_prompt(&rows(12)),
            format!("{}\n⋯ 2 more lines", rows(10))
        );
    }

    #[test]
    fn a_card_prompt_counts_a_paste_as_one_row() {
        let prompt = format!("{}\n{OPEN}\n{}\n</pasted_content>", rows(9), rows(500));

        assert_eq!(
            plain_prompt(&prompt),
            format!("{}\n[Pasted text · 500 lines]", rows(9))
        );
    }

    #[test]
    fn a_long_answer_keeps_its_first_and_last_30_rows() {
        let tail = (71..=100)
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n");

        assert_eq!(plain_folded(&rows(69), ANSWER_FOLD), rows(69));
        assert_eq!(
            plain_folded(&rows(100), ANSWER_FOLD),
            format!("{}\n⋯ 40 more lines\n{tail}", rows(30))
        );
    }

    #[test]
    fn a_result_keeps_its_first_10_and_last_5_rows() {
        let tail = (16..=20)
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n");

        assert_eq!(
            plain_folded(&rows(20), RESULT_FOLD),
            format!("{}\n⋯ 5 more lines\n{tail}", rows(10))
        );
    }
}
