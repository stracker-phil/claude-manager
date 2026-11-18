//! What Claude Code puts into the context from an instructions file (CLAUDE.md, a rule, the memory index, an
//! imported file): block HTML comments are left out, and the memory index stops after its first lines or bytes.

use std::borrow::Cow;

use super::sources::memory::MEMORY_INDEX_LINES;

/// The memory index also stops after this many bytes, whichever limit comes first.
pub const MEMORY_INDEX_BYTES: usize = 25 * 1024;

/// `text` without its block HTML comments: a comment that starts a line, through the line that closes it. Fenced
/// code blocks are kept as written.
pub fn without_block_comments(text: &str) -> Cow<'_, str> {
    if !text.contains("<!--") {
        return Cow::Borrowed(text);
    }
    let mut kept = String::with_capacity(text.len());
    let mut fence: Option<&str> = None;
    let mut in_comment = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if in_comment {
            in_comment = !line.contains("-->");
            continue;
        }
        match (fence, fence_marker(trimmed)) {
            (None, Some(marker)) => fence = Some(marker),
            (Some(open), Some(marker)) if open == marker => fence = None,
            (None, None) => {
                if let Some(rest) = trimmed.strip_prefix("<!--") {
                    in_comment = !rest.contains("-->");
                    continue;
                }
            }
            _ => {}
        }
        kept.push_str(line);
    }
    Cow::Owned(kept)
}

/// The marker a line opening or closing a fenced code block starts with.
fn fence_marker(trimmed: &str) -> Option<&'static str> {
    ["```", "~~~"]
        .into_iter()
        .find(|marker| trimmed.starts_with(marker))
}

/// The part of the memory index Claude Code loads: its first `MEMORY_INDEX_LINES` lines, at most
/// `MEMORY_INDEX_BYTES` (cut at a line end), and how many lines are left out.
pub fn memory_head(text: &str) -> (&str, usize) {
    let mut end = 0;
    for line in text.split_inclusive('\n').take(MEMORY_INDEX_LINES) {
        if end + line.len() > MEMORY_INDEX_BYTES {
            break;
        }
        end += line.len();
    }
    let kept = &text[..end];
    (
        kept.strip_suffix('\n').unwrap_or(kept),
        text[end..].lines().count(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled_lines(count: usize, width: usize) -> String {
        vec!["x".repeat(width); count].join("\n")
    }

    #[test]
    fn text_without_a_comment_is_borrowed_unchanged() {
        let text = "Use tabs.\n```\ncode\n```\n";

        assert!(matches!(without_block_comments(text), Cow::Borrowed(same) if same == text));
    }

    #[test]
    fn a_comment_that_starts_a_line_goes_through_the_line_that_closes_it() {
        for (text, expected) in [
            ("a\n<!-- c -->\nb\n", "a\nb\n"),
            ("a\n<!--\nx\ny\n-->\nb", "a\nb"),
            ("a\n  <!-- indented -->\nb", "a\nb"),
            ("a\n<!-- c --> and text after\nb", "a\nb"),
            ("a\n<!-- open\nx\n--> text after the close\nb", "a\nb"),
            ("a\n<!-- c -->", "a\n"),
            ("a\n<!-- never closed\nb\nc", "a\n"),
            ("<!-- one -->\n<!-- two -->\nb", "b"),
        ] {
            assert_eq!(without_block_comments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_comment_in_the_middle_of_a_line_stays() {
        let text = "Use tabs <!-- for now --> everywhere\n";

        assert_eq!(without_block_comments(text), text);
    }

    #[test]
    fn comments_inside_fenced_blocks_stay_and_those_after_the_fence_go() {
        for (text, expected) in [
            (
                "```html\n<!-- shown -->\n```\n<!-- hidden -->\nb",
                "```html\n<!-- shown -->\n```\nb",
            ),
            (
                "~~~\n<!-- shown\nstill shown -->\n~~~\n<!-- hidden -->\nb",
                "~~~\n<!-- shown\nstill shown -->\n~~~\nb",
            ),
            (
                "```\n~~~\n<!-- shown -->\n```\n<!-- hidden -->\nb",
                "```\n~~~\n<!-- shown -->\n```\nb",
            ),
        ] {
            assert_eq!(without_block_comments(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_short_memory_index_is_kept_whole() {
        for (text, expected) in [
            ("", ""),
            ("- a\n- b", "- a\n- b"),
            ("- a\n- b\n", "- a\n- b"),
        ] {
            assert_eq!(memory_head(text), (expected, 0), "{text:?}");
        }
    }

    #[test]
    fn the_memory_head_stops_after_the_line_limit_and_counts_the_lines_left_out() {
        for (lines, kept, left_out) in [(200, 200, 0), (201, 200, 1), (230, 200, 30)] {
            let text = filled_lines(lines, 5);

            assert_eq!(
                memory_head(&text),
                (filled_lines(kept, 5).as_str(), left_out),
                "{lines} lines"
            );
        }
    }

    #[test]
    fn the_memory_head_stops_at_the_byte_limit_at_a_line_end() {
        let text = filled_lines(100, 300);
        let fitting = MEMORY_INDEX_BYTES / 301;

        let (head, left_out) = memory_head(&text);

        assert_eq!(MEMORY_INDEX_BYTES, 25_600);
        assert_eq!(head, filled_lines(fitting, 300));
        assert_eq!(left_out, 100 - fitting);
    }

    #[test]
    fn a_first_line_over_the_byte_limit_leaves_everything_out() {
        let text = format!("{}\nsecond", "x".repeat(MEMORY_INDEX_BYTES + 1));

        assert_eq!(memory_head(&text), ("", 2));
    }
}
