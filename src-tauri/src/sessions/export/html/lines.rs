//! A text as the page's lines: code blocks highlighted without their fences, and in Claude's text inline code,
//! bold and headings marked up without their Markdown signs.

use super::escape;
use super::highlight::highlight;
use super::table::{table_html, table_rows};
use crate::sessions::export::text::{Fold, Piece, lines_label, paste_label, pieces};

#[derive(Debug, PartialEq)]
pub enum Line {
    Text(String),
    Code(String),
    Pasted {
        label: String,
        lines: Vec<Line>,
    },
    /// A whole Markdown table: it folds as one line.
    Table(String),
}

/// Claude writes Markdown; the owner's prompts are shown as typed, only their code blocks colored.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Inline {
    Markdown,
    Plain,
}

/// The prompt as lines, each paste folded into one line that opens to its content.
pub fn prompt_lines(prompt: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    for piece in pieces(prompt) {
        match piece {
            Piece::Text(text) => lines.extend(text_lines(text, Inline::Plain)),
            Piece::Pasted(pasted) => lines.push(Line::Pasted {
                label: paste_label(pasted),
                lines: text_lines(pasted, Inline::Plain),
            }),
        }
    }
    lines
}

pub fn text_lines(text: &str, inline: Inline) -> Vec<Line> {
    let source: Vec<&str> = text.split('\n').collect();
    let mut lines = Vec::new();
    let mut at = 0;
    while at < source.len() {
        let line = source[at];
        if let Some((fence, language)) = opening(line) {
            let code = &source[at + 1..];
            let end = code
                .iter()
                .position(|line| closes(line, &fence))
                .unwrap_or(code.len());
            lines.extend(
                highlight(&code[..end], &language)
                    .into_iter()
                    .map(Line::Code),
            );
            at += 1 + end + 1;
        } else if let Some(rows) = if inline == Inline::Markdown {
            table_rows(&source[at..])
        } else {
            None
        } {
            lines.push(Line::Table(table_html(&source[at..at + rows])));
            at += rows;
        } else {
            lines.push(Line::Text(match inline {
                Inline::Markdown => markdown_line(line),
                Inline::Plain => escape(line),
            }));
            at += 1;
        }
    }
    lines
}

/// A fence of three or more backticks or tildes, and the language named after it.
fn opening(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim_start();
    let sign = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let fence: String = trimmed.chars().take_while(|c| *c == sign).collect();
    let info = &trimmed[fence.len()..];
    if fence.len() < 3 || (sign == '`' && info.contains('`')) {
        return None;
    }
    let language = info.split_whitespace().next().unwrap_or("").to_string();
    Some((fence, language))
}

fn closes(line: &str, fence: &str) -> bool {
    let trimmed = line.trim();
    let sign = fence.chars().next().unwrap_or('`');
    trimmed.len() >= fence.len() && trimmed.chars().all(|c| c == sign)
}

/// `lines` with the part `fold` hides behind a checkbox toggle; the page has no scripts.
pub fn folded(lines: &[Line], fold: Fold) -> String {
    match fold.hidden(lines.len()) {
        None => html(lines),
        Some(hidden) => format!(
            "{}<div class=\"fold\"><div class=\"folded\">{}</div><label><input type=\"checkbox\">\
             <span class=\"more\">Show more · {}</span><span class=\"less\">Show less</span></label></div>{}",
            html(&lines[..hidden.start]),
            html(&lines[hidden.clone()]),
            lines_label(hidden.len()),
            html(&lines[hidden.end..]),
        ),
    }
}

/// Text lines joined for a pre-wrapped box, each run of code lines as a block; blank lines at the edges and
/// beside a block go, the block's margin stands in for them.
fn html(lines: &[Line]) -> String {
    lines
        .chunk_by(|a, b| {
            matches!(
                (a, b),
                (Line::Text(_), Line::Text(_)) | (Line::Code(_), Line::Code(_))
            )
        })
        .map(|group| match &group[0] {
            Line::Text(_) => text_html(group),
            Line::Code(_) => code_html(group),
            Line::Pasted { label, lines } => paste_html(label, lines),
            Line::Table(table) => table.clone(),
        })
        .collect()
}

fn text_html(group: &[Line]) -> String {
    let texts: Vec<&str> = group
        .iter()
        .filter_map(|line| match line {
            Line::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let start = texts.iter().position(|text| !text.trim().is_empty());
    let end = texts.iter().rposition(|text| !text.trim().is_empty());
    match (start, end) {
        (Some(start), Some(end)) => texts[start..=end].join("\n"),
        _ => String::new(),
    }
}

fn code_html(group: &[Line]) -> String {
    let code: Vec<&str> = group
        .iter()
        .filter_map(|line| match line {
            Line::Code(code) => Some(code.as_str()),
            _ => None,
        })
        .collect();
    format!("<pre class=\"code\">{}</pre>", code.join("\n"))
}

fn paste_html(label: &str, lines: &[Line]) -> String {
    format!(
        "<details class=\"paste\"><summary>{}</summary><div class=\"pasted\">{}</div></details>",
        escape(label),
        html(lines)
    )
}

/// Headings are bold without their `#`s.
fn markdown_line(line: &str) -> String {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return format!("<strong>{}</strong>", inline_html(line[hashes..].trim()));
    }
    inline_html(line)
}

enum Span<'a> {
    Text(&'a str),
    Code(&'a str),
}

pub(super) fn inline_html(line: &str) -> String {
    let spans = code_spans(line);
    let markers = bold_markers(&spans);
    let mut html = String::new();
    for (index, span) in spans.iter().enumerate() {
        match span {
            Span::Code(code) => html.push_str(&format!("<code>{}</code>", escape(code))),
            Span::Text(text) => {
                let mut from = 0;
                for (at, open) in markers
                    .iter()
                    .filter(|(span, ..)| *span == index)
                    .map(|(_, at, open)| (*at, *open))
                {
                    html.push_str(&escape(&text[from..at]));
                    html.push_str(if open { "<strong>" } else { "</strong>" });
                    from = at + 2;
                }
                html.push_str(&escape(&text[from..]));
            }
        }
    }
    html
}

/// `line` cut into text and inline code; a backtick run without a closing run of the same length stays text.
fn code_spans(line: &str) -> Vec<Span<'_>> {
    let mut spans = Vec::new();
    let mut rest = line;
    let mut text_from = 0;
    let mut at = 0;
    while let Some(offset) = rest[at..].find('`') {
        let start = at + offset;
        let run = rest[start..].chars().take_while(|c| *c == '`').count();
        let after = start + run;
        match closing_run(&rest[after..], run) {
            Some(close) => {
                if text_from < start {
                    spans.push(Span::Text(&rest[text_from..start]));
                }
                spans.push(Span::Code(trim_one_space(&rest[after..after + close])));
                rest = &rest[after + close + run..];
                text_from = 0;
                at = 0;
            }
            None => at = after,
        }
    }
    if !rest[text_from..].is_empty() {
        spans.push(Span::Text(&rest[text_from..]));
    }
    spans
}

/// Where a run of exactly `run` backticks starts in `text`.
fn closing_run(text: &str, run: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let end = at + bytes[at..].iter().take_while(|b| **b == b'`').count();
        if end - at == run {
            return Some(at);
        }
        at = end;
    }
    None
}

fn trim_one_space(code: &str) -> &str {
    match code
        .strip_prefix(' ')
        .and_then(|code| code.strip_suffix(' '))
    {
        Some(inner) if !inner.trim().is_empty() => inner,
        _ => code,
    }
}

/// The `**` pairs in the text spans as (span, byte offset, opens); a pair that opens before a space or closes
/// after one stays text, as does a last `**` without a partner.
fn bold_markers(spans: &[Span]) -> Vec<(usize, usize, bool)> {
    let found: Vec<(usize, usize)> = spans
        .iter()
        .enumerate()
        .flat_map(|(index, span)| match span {
            Span::Text(text) => text
                .match_indices("**")
                .map(|(at, _)| (index, at))
                .collect(),
            Span::Code(_) => Vec::new(),
        })
        .collect();
    // At a span's edge the neighbour is inline code, which counts as a word.
    let after = |(span, at): (usize, usize)| match &spans[span] {
        Span::Text(text) => text[at + 2..]
            .chars()
            .next()
            .or_else(|| (span + 1 < spans.len()).then_some('`')),
        Span::Code(_) => None,
    };
    let before = |(span, at): (usize, usize)| match &spans[span] {
        Span::Text(text) => text[..at]
            .chars()
            .next_back()
            .or_else(|| (span > 0).then_some('`')),
        Span::Code(_) => None,
    };
    let word = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    found
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|[open, close]| word(after(*open)) && word(before(*close)))
        .flat_map(|[open, close]| [(open.0, open.1, true), (close.0, close.1, false)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::export::text::{ANSWER_FOLD, PROMPT_FOLD, RESULT_FOLD};

    fn markdown(text: &str) -> String {
        html(&text_lines(text, Inline::Markdown))
    }

    fn plain(text: &str) -> String {
        html(&text_lines(text, Inline::Plain))
    }

    fn numbered(range: std::ops::RangeInclusive<usize>) -> String {
        range
            .map(|n| format!("r{n}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn text_rows(count: usize) -> Vec<Line> {
        (1..=count).map(|n| Line::Text(format!("r{n}"))).collect()
    }

    #[test]
    fn a_fenced_block_becomes_code_lines_without_its_fences() {
        let lines = text_lines("before\n```nolang\n<b>\nx & y\n```\nafter", Inline::Plain);

        assert_eq!(
            lines,
            [
                Line::Text("before".into()),
                Line::Code("&lt;b&gt;".into()),
                Line::Code("x &amp; y".into()),
                Line::Text("after".into()),
            ]
        );
        assert_eq!(
            html(&lines),
            "before<pre class=\"code\">&lt;b&gt;\nx &amp; y</pre>after"
        );
    }

    #[test]
    fn tilde_fences_and_longer_closing_fences_work() {
        assert_eq!(
            text_lines("~~~nolang\nx\n~~~", Inline::Plain),
            [Line::Code("x".into())]
        );
        assert_eq!(
            text_lines("```nolang\nx\n````", Inline::Plain),
            [Line::Code("x".into())]
        );
        assert_eq!(
            text_lines("  ```nolang\nx\n  ```", Inline::Plain),
            [Line::Code("x".into())]
        );
    }

    #[test]
    fn an_unclosed_fence_runs_to_the_end_of_the_text() {
        assert_eq!(
            text_lines("intro\n```nolang\nx\ny", Inline::Plain),
            [
                Line::Text("intro".into()),
                Line::Code("x".into()),
                Line::Code("y".into())
            ]
        );
    }

    #[test]
    fn fewer_than_three_signs_or_a_backtick_in_the_info_is_not_a_fence() {
        for text in ["``x``", "``\nx\n``", "```a`b\nx"] {
            let lines = text_lines(text, Inline::Plain);

            assert!(
                lines.iter().all(|line| matches!(line, Line::Text(_))),
                "{text}: {lines:?}"
            );
        }
    }

    #[test]
    fn blank_lines_at_the_edges_and_beside_a_block_are_dropped() {
        assert_eq!(
            plain("\n\na\n\n```nolang\nc\n```\n\nb\n"),
            "a<pre class=\"code\">c</pre>b"
        );
    }

    #[test]
    fn blank_lines_between_text_lines_stay() {
        assert_eq!(plain("a\n\nb"), "a\n\nb");
    }

    #[test]
    fn a_known_language_colors_the_block() {
        let page = plain("```rust\nfn main() {}\n```");

        assert!(page.starts_with("<pre class=\"code\">"), "{page}");
        assert!(page.contains("<span class=\"hl-keyword\">"), "{page}");
        assert!(!page.contains("```"), "{page}");
    }

    #[test]
    fn markdown_inline_code_loses_its_backticks_and_is_escaped() {
        for (input, expected) in [
            ("use `cargo test` now", "use <code>cargo test</code> now"),
            ("a `<i>` & b", "a <code>&lt;i&gt;</code> &amp; b"),
            ("`` a`b ``", "<code>a`b</code>"),
            ("`  x  `", "<code> x </code>"),
            ("`a` and `b`", "<code>a</code> and <code>b</code>"),
        ] {
            assert_eq!(markdown(input), expected, "{input}");
        }
    }

    #[test]
    fn a_backtick_run_without_a_closing_run_stays_text() {
        for (input, expected) in [
            ("a ` b", "a ` b"),
            ("a ``x` b", "a ``x` b"),
            ("`open and `` other", "`open and `` other"),
        ] {
            assert_eq!(markdown(input), expected, "{input}");
        }
    }

    #[test]
    fn markdown_bold_loses_its_stars_unless_whitespace_hugs_them() {
        for (input, expected) in [
            ("**bold** text", "<strong>bold</strong> text"),
            ("a **b c** d", "a <strong>b c</strong> d"),
            ("** not**", "** not**"),
            ("**not **", "**not **"),
            ("lone ** here", "lone ** here"),
            (
                "**a** and **b**",
                "<strong>a</strong> and <strong>b</strong>",
            ),
        ] {
            assert_eq!(markdown(input), expected, "{input}");
        }
    }

    #[test]
    fn bold_can_surround_inline_code_and_code_keeps_its_stars() {
        assert_eq!(
            markdown("**bold `code`**"),
            "<strong>bold <code>code</code></strong>"
        );
        assert_eq!(markdown("`a ** b ** c`"), "<code>a ** b ** c</code>");
    }

    #[test]
    fn a_markdown_heading_is_bold_without_its_hashes() {
        for (input, expected) in [
            ("# Title", "<strong>Title</strong>"),
            ("### Deep `x`", "<strong>Deep <code>x</code></strong>"),
            ("#Title", "#Title"),
            ("####### seven", "####### seven"),
        ] {
            assert_eq!(markdown(input), expected, "{input}");
        }
    }

    #[test]
    fn plain_inline_only_escapes() {
        assert_eq!(plain("# T **b** `c` <i>"), "# T **b** `c` &lt;i&gt;");
    }

    #[test]
    fn a_paste_in_a_prompt_is_one_line_that_opens_to_its_content() {
        let lines = prompt_lines("see\n<pasted_content id=\"1\">\na\n<b>\n</pasted_content>");

        assert_eq!(
            lines,
            [
                Line::Text("see".into()),
                Line::Pasted {
                    label: "Pasted text · 2 lines".into(),
                    lines: vec![Line::Text("a".into()), Line::Text("&lt;b&gt;".into())],
                },
            ]
        );
        assert_eq!(
            html(&lines),
            "see<details class=\"paste\"><summary>Pasted text · 2 lines</summary>\
             <div class=\"pasted\">a\n&lt;b&gt;</div></details>"
        );
    }

    #[test]
    fn a_prompt_is_shown_as_typed_with_only_its_code_blocks_marked_up() {
        assert_eq!(
            prompt_lines("Run `ls` and **go**"),
            [Line::Text("Run `ls` and **go**".into())]
        );
        assert_eq!(
            prompt_lines("a\n```nolang\nx\n```"),
            [Line::Text("a".into()), Line::Code("x".into())]
        );
    }

    #[test]
    fn a_code_block_inside_a_paste_is_a_block_in_the_pasted_content() {
        let lines = prompt_lines("<pasted_content id=\"1\">\n```nolang\nx\n```\n</pasted_content>");

        assert_eq!(
            html(&lines),
            "<details class=\"paste\"><summary>Pasted text · 3 lines</summary>\
             <div class=\"pasted\"><pre class=\"code\">x</pre></div></details>"
        );
    }

    #[test]
    fn a_short_text_is_not_folded() {
        let lines = text_rows(10);

        assert_eq!(folded(&lines, PROMPT_FOLD), numbered(1..=10));
    }

    fn fold_of(hidden: &str, count: &str) -> String {
        format!(
            "<div class=\"fold\"><div class=\"folded\">{hidden}</div><label><input type=\"checkbox\">\
             <span class=\"more\">Show more · {count}</span><span class=\"less\">Show less</span></label></div>"
        )
    }

    #[test]
    fn a_prompt_folds_everything_after_its_tenth_row() {
        assert_eq!(
            folded(&text_rows(12), PROMPT_FOLD),
            format!("{}{}", numbered(1..=10), fold_of("r11\nr12", "2 lines"))
        );
        assert_eq!(
            folded(&text_rows(11), PROMPT_FOLD),
            format!("{}{}", numbered(1..=10), fold_of("r11", "1 line"))
        );
    }

    #[test]
    fn an_answer_keeps_its_first_and_last_30_rows_around_the_fold() {
        assert_eq!(folded(&text_rows(69), ANSWER_FOLD), numbered(1..=69));
        assert_eq!(
            folded(&text_rows(100), ANSWER_FOLD),
            format!(
                "{}{}{}",
                numbered(1..=30),
                fold_of(&numbered(31..=70), "40 lines"),
                numbered(71..=100)
            )
        );
    }

    #[test]
    fn a_result_keeps_its_first_10_and_last_5_rows_around_the_fold() {
        assert_eq!(
            folded(&text_rows(20), RESULT_FOLD),
            format!(
                "{}{}{}",
                numbered(1..=10),
                fold_of(&numbered(11..=15), "5 lines"),
                numbered(16..=20)
            )
        );
    }

    const TABLE: &str = "| Name | Qty |\n|:--|--:|\n| `a|b` | **2** |";

    #[test]
    fn a_header_a_delimiter_row_and_rows_become_one_table() {
        let lines = text_lines(TABLE, Inline::Markdown);

        assert_eq!(lines.len(), 1);
        assert!(matches!(lines[0], Line::Table(_)));
        assert_eq!(
            html(&lines),
            "<table class=\"md\"><thead><tr><th>Name</th><th class=\"right\">Qty</th></tr></thead>\
             <tbody><tr><td><code>a|b</code></td><td class=\"right\"><strong>2</strong></td></tr></tbody></table>"
        );
    }

    #[test]
    fn the_delimiter_row_sets_each_columns_alignment() {
        assert_eq!(
            markdown("| a | b | c | d |\n|---|:-:|--:|:--|\n| 1 | 2 | 3 | 4 |"),
            "<table class=\"md\"><thead><tr><th>a</th><th class=\"center\">b</th><th class=\"right\">c</th><th>d</th></tr></thead>\
             <tbody><tr><td>1</td><td class=\"center\">2</td><td class=\"right\">3</td><td>4</td></tr></tbody></table>"
        );
    }

    #[test]
    fn an_escaped_bar_is_a_literal_bar_in_a_cell() {
        assert_eq!(
            markdown("| a \\| b | c |\n|---|---|\n| 1 | 2 |"),
            "<table class=\"md\"><thead><tr><th>a | b</th><th>c</th></tr></thead>\
             <tbody><tr><td>1</td><td>2</td></tr></tbody></table>"
        );
    }

    #[test]
    fn table_cells_are_escaped() {
        assert_eq!(
            markdown("| <b> & |\n|---|"),
            "<table class=\"md\"><thead><tr><th>&lt;b&gt; &amp;</th></tr></thead><tbody></tbody></table>"
        );
    }

    #[test]
    fn rows_after_the_table_and_text_around_it_stay_outside() {
        assert_eq!(
            markdown("intro\n| h |\n|---|\n| 1 |\nafter"),
            "intro<table class=\"md\"><thead><tr><th>h</th></tr></thead>\
             <tbody><tr><td>1</td></tr></tbody></table>after"
        );
    }

    #[test]
    fn lines_without_a_valid_delimiter_row_stay_text() {
        for text in [
            "| a |\n| b |",
            "| a |\n|---|x|",
            "| a |",
            "a\n|---|\n| 1 |",
            "| a |\n---",
        ] {
            assert_eq!(markdown(text), text, "{text}");
        }
    }

    #[test]
    fn prompts_never_get_tables() {
        assert_eq!(plain(TABLE), TABLE);
        assert!(
            text_lines(TABLE, Inline::Plain)
                .iter()
                .all(|line| matches!(line, Line::Text(_)))
        );
        assert!(
            prompt_lines(TABLE)
                .iter()
                .all(|line| matches!(line, Line::Text(_)))
        );
    }

    #[test]
    fn a_table_counts_as_one_line_when_folding() {
        let mut lines = text_lines("| h |\n|---|\n| 1 |\n| 2 |\n| 3 |", Inline::Markdown);
        lines.extend(text_rows(9));

        assert_eq!(lines.len(), 10);
        assert!(!folded(&lines, PROMPT_FOLD).contains("class=\"fold\""));

        lines.push(Line::Text("last".into()));
        assert!(
            folded(&lines, PROMPT_FOLD).contains("<span class=\"more\">Show more · 1 line</span>")
        );
    }
}
