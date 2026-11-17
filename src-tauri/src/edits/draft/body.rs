//! A body's blank lines and line endings: the editor shows the body without its leading and trailing blank lines,
//! and saving puts back the ones the file had and its line endings, so only what was edited changes.

/// `text` split into its leading blank lines, the content, and what follows the content's last character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trimmed<'a> {
    pub lead: &'a str,
    pub core: &'a str,
    pub trail: &'a str,
}

/// Splits off the blank lines before the first line with text and everything after that text's last line.
pub fn trim_blank_lines(text: &str) -> Trimmed<'_> {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        start += line.len();
    }
    if start == text.len() {
        return Trimmed {
            lead: "",
            core: "",
            trail: text,
        };
    }
    let content_end = text.trim_end().len();
    // The end of the last line with text, its trailing spaces kept.
    let end = text[content_end..]
        .find(['\n', '\r'])
        .map_or(text.len(), |at| content_end + at);
    Trimmed {
        lead: &text[..start],
        core: &text[start..end],
        trail: &text[end..],
    }
}

/// Whether most of `text`'s line endings are Windows ones.
pub fn uses_crlf(text: &str) -> bool {
    let crlf = text.matches("\r\n").count();
    crlf > text.matches('\n').count() - crlf
}

/// `text` (from the page, with `\n` endings) with the file's line endings.
pub fn with_line_endings(text: &str, crlf: bool) -> String {
    let unix = text.replace("\r\n", "\n");
    if crlf {
        unix.replace('\n', "\r\n")
    } else {
        unix
    }
}

/// The new body: the edited `draft` between the blank lines `original` had; `original` as it is when the draft
/// shows it unchanged. A body that was empty gets a final line break, so the file ends with one.
pub fn restore(original: &str, draft: &str, crlf: bool) -> String {
    if shown(original) == shown(draft) {
        return original.to_string();
    }
    let before = trim_blank_lines(original);
    let edited = with_line_endings(draft, crlf);
    let core = trim_blank_lines(&edited).core;
    if core.is_empty() {
        return format!("{}{}", before.lead, before.trail);
    }
    let newline = if crlf { "\r\n" } else { "\n" };
    let trail = if before.core.is_empty() && !before.trail.contains('\n') {
        newline
    } else {
        before.trail
    };
    format!("{}{core}{trail}", before.lead)
}

/// What the editor shows of a body.
pub fn shown(body: &str) -> String {
    trim_blank_lines(body).core.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_lines_are_split_off_around_the_content() {
        for (text, lead, core, trail) in [
            ("", "", "", ""),
            ("\n\n", "", "", "\n\n"),
            ("Body", "", "Body", ""),
            ("Body\n", "", "Body", "\n"),
            ("\n  \nBody  \n\n", "\n  \n", "Body  ", "\n\n"),
            ("Line one\nLine two\r\n", "", "Line one\nLine two", "\r\n"),
            ("  indented\n", "", "  indented", "\n"),
            ("one\n\ntwo\n", "", "one\n\ntwo", "\n"),
        ] {
            assert_eq!(
                trim_blank_lines(text),
                Trimmed { lead, core, trail },
                "{text:?}"
            );
        }
    }

    #[test]
    fn restoring_puts_the_edited_content_between_the_original_blank_lines() {
        for (original, draft, crlf, expected) in [
            ("\nOld\n\n", "New", false, "\nNew\n\n"),
            ("\n\nOld", "New text\nmore", false, "\n\nNew text\nmore"),
            ("Old\r\n", "a\nb", true, "a\r\nb\r\n"),
            ("\nOld\n", "\n\nNew\n\n", false, "\nNew\n"),
            ("Old\n", "", false, "\n"),
        ] {
            assert_eq!(
                restore(original, draft, crlf),
                expected,
                "{original:?} <- {draft:?}"
            );
        }
    }

    #[test]
    fn a_body_that_was_empty_gets_a_final_line_break() {
        for (original, crlf, expected) in [
            ("", false, "New\n"),
            ("", true, "New\r\n"),
            ("  ", false, "New\n"),
            ("\n\n", false, "New\n\n"),
        ] {
            assert_eq!(restore(original, "New", crlf), expected, "{original:?}");
        }
    }

    #[test]
    fn the_editor_shows_the_body_without_blank_lines_and_with_unix_endings() {
        for (body, expected) in [
            ("\n\nBody\r\nmore\r\n\n", "Body\nmore"),
            ("", ""),
            (" \n\t\n", ""),
            ("  indented\n", "  indented"),
        ] {
            assert_eq!(shown(body), expected, "{body:?}");
        }
    }

    #[test]
    fn line_endings_follow_the_file_without_doubling() {
        for (text, crlf, expected) in [
            ("a\nb", true, "a\r\nb"),
            ("a\r\nb", true, "a\r\nb"),
            ("a\r\nb", false, "a\nb"),
            ("a\nb", false, "a\nb"),
        ] {
            assert_eq!(with_line_endings(text, crlf), expected, "{text:?} {crlf}");
        }
    }

    #[test]
    fn a_text_uses_windows_endings_when_most_lines_do() {
        for (text, expected) in [
            ("a\r\nb\r\nc\n", true),
            ("a\r\nb\r\n", true),
            ("a\r\nb\n", false),
            ("a\nb\r\nc\n", false),
            ("a\nb\n", false),
            ("no line break", false),
            ("", false),
        ] {
            assert_eq!(uses_crlf(text), expected, "{text:?}");
        }
    }

    #[test]
    fn a_body_the_draft_shows_unchanged_is_kept_as_it_is() {
        for original in ["\nOne\r\nTwo\nThree  \n\n", "Body", "", "  \n"] {
            assert_eq!(restore(original, &shown(original), false), original);
            assert_eq!(restore(original, &shown(original), true), original);
        }
    }
}
