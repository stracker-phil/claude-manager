//! A shared session as one self-contained HTML page in a console look: inline CSS, no scripts, light and dark.

mod highlight;
mod lines;
mod style;
mod table;

use super::text::{ANSWER_FOLD, PROMPT_FOLD, RESULT_FOLD};
use super::{Heading, escape};
use crate::sessions::transcript::TranscriptEntry;
use crate::sessions::turns::{Turn, TurnBlock};
use lines::{Inline, Line, folded, prompt_lines, text_lines};

pub fn render(heading: &Heading, blocks: &[TurnBlock]) -> String {
    let mut screen = String::new();
    for block in blocks {
        match block {
            TurnBlock::Turn(turn) => screen.push_str(&turn_html(turn)),
            TurnBlock::Compaction { amount } => screen.push_str(&compaction_html(amount)),
        }
    }
    let title = escape(&heading.title);
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n\
         <style>{}</style>\n</head>\n<body>\n<main class=\"console\">\n\
         <header class=\"bar\"><span class=\"dot\"></span><span class=\"dot\"></span><span class=\"dot\"></span>\
         <span class=\"title\">{title}</span><span class=\"meta\">{}</span></header>\n\
         <div class=\"screen\">\n{screen}</div>\n</main>\n</body>\n</html>\n",
        style::STYLE,
        escape(&heading.meta)
    )
}

fn turn_html(turn: &Turn) -> String {
    let mut rows = String::new();
    if let Some(prompt) = &turn.prompt {
        rows.push_str(&row(
            "prompt",
            "❯",
            &folded(&prompt_lines(prompt), PROMPT_FOLD),
        ));
    }
    if !turn.activity.is_empty() {
        rows.push_str(&row("activity", "⎿", &escape(&turn.activity)));
    }
    for step in &turn.steps {
        rows.push_str(&step_html(step));
    }
    if let Some(answer) = &turn.answer {
        rows.push_str(&row("answer", "⏺", &claude_text(answer)));
    }
    format!("<section class=\"turn\">\n{rows}</section>\n")
}

fn step_html(step: &TranscriptEntry) -> String {
    match step {
        TranscriptEntry::Tool {
            name,
            summary,
            result,
        } => tool_html(name, summary, result),
        TranscriptEntry::Answer { text, .. } => row("aside", "⏺", &claude_text(text)),
        TranscriptEntry::Prompt { .. } | TranscriptEntry::Compaction { .. } => String::new(),
    }
}

fn tool_html(name: &str, summary: &str, result: &str) -> String {
    let call = if summary.is_empty() {
        format!("<b>{}</b>", escape(name))
    } else {
        format!("<b>{}</b>({})", escape(name), escape(summary))
    };
    let mut html = row("tool", "⏺", &call);
    if !result.is_empty() {
        let lines: Vec<Line> = result
            .split('\n')
            .map(|line| Line::Text(escape(line)))
            .collect();
        html.push_str(&format!(
            "<div class=\"result\">{}</div>\n",
            folded(&lines, RESULT_FOLD)
        ));
    }
    html
}

fn claude_text(text: &str) -> String {
    folded(&text_lines(text, Inline::Markdown), ANSWER_FOLD)
}

fn compaction_html(amount: &str) -> String {
    let label = if amount.is_empty() {
        "Compacted".to_string()
    } else {
        format!("Compacted at {}", escape(amount))
    };
    format!("<div class=\"compaction\">{label}</div>\n")
}

fn row(class: &str, mark: &str, html: &str) -> String {
    format!(
        "<div class=\"row {class}\"><span class=\"mark\">{mark}</span><div class=\"text\">{html}</div></div>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::export::tests::{aside, heading, tool, turn};

    fn page_of(turn: Turn) -> String {
        render(&heading("Fix it", "Nov 16, 2026"), &[TurnBlock::Turn(turn)])
    }

    #[test]
    fn a_page_is_a_full_document_with_the_title_and_meta() {
        let page = render(&heading("Fix it", "Nov 16, 2026 · claude-opus-5-5"), &[]);

        assert!(page.starts_with("<!doctype html>\n<html lang=\"en\">"));
        assert!(page.ends_with("</main>\n</body>\n</html>\n"));
        assert!(page.contains("<title>Fix it</title>"));
        assert!(page.contains("<span class=\"title\">Fix it</span>"));
        assert!(page.contains("<span class=\"meta\">Nov 16, 2026 · claude-opus-5-5</span>"));
    }

    #[test]
    fn text_is_escaped_so_a_prompt_cannot_bring_markup_or_scripts() {
        let page = render(
            &heading("A & B <i>", "say \"hi\""),
            &[TurnBlock::Turn(Turn {
                steps: vec![
                    tool("Bash", "echo \"<b>\"", "<script>x</script>"),
                    aside("a < b"),
                ],
                answer: Some("1 > 0 & true".into()),
                ..turn("<script>alert(\"x\") & more</script>")
            })],
        );

        assert!(page.contains("<title>A &amp; B &lt;i&gt;</title>"));
        assert!(page.contains("say &quot;hi&quot;"));
        assert!(page.contains("&lt;script&gt;alert(&quot;x&quot;) &amp; more&lt;/script&gt;"));
        assert!(page.contains("<b>Bash</b>(echo &quot;&lt;b&gt;&quot;)"));
        assert!(page.contains("<div class=\"result\">&lt;script&gt;x&lt;/script&gt;</div>"));
        assert!(page.contains("a &lt; b"));
        assert!(page.contains("1 &gt; 0 &amp; true"));
        assert!(!page.contains("<script"));
    }

    #[test]
    fn each_kind_of_content_has_its_row_class() {
        let page = page_of(Turn {
            activity: "Read 1 file".into(),
            steps: vec![
                tool("Read", "src/a.ts", "line1\nline2"),
                tool("Bash", "", ""),
                aside("Looking."),
            ],
            answer: Some("Done.".into()),
            ..turn("Fix it.")
        });

        for expected in [
            "<section class=\"turn\">\n",
            "<div class=\"row prompt\"><span class=\"mark\">❯</span><div class=\"text\">Fix it.</div></div>\n",
            "<div class=\"row activity\"><span class=\"mark\">⎿</span><div class=\"text\">Read 1 file</div></div>\n",
            "<div class=\"row tool\"><span class=\"mark\">⏺</span><div class=\"text\"><b>Read</b>(src/a.ts)</div></div>\n<div class=\"result\">line1\nline2</div>\n",
            "<div class=\"row tool\"><span class=\"mark\">⏺</span><div class=\"text\"><b>Bash</b></div></div>\n",
            "<div class=\"row aside\"><span class=\"mark\">⏺</span><div class=\"text\">Looking.</div></div>\n",
            "<div class=\"row answer\"><span class=\"mark\">⏺</span><div class=\"text\">Done.</div></div>\n</section>\n",
        ] {
            assert!(page.contains(expected), "{expected}\n{page}");
        }
    }

    #[test]
    fn a_tool_without_a_result_has_no_result_box() {
        let page = page_of(Turn {
            steps: vec![tool("Read", "src/a.ts", "")],
            ..turn("Go.")
        });

        assert!(!page.contains("<div class=\"result\">"));
    }

    #[test]
    fn a_compaction_is_a_labelled_divider() {
        let page = render(
            &heading("Fix it", ""),
            &[
                TurnBlock::Compaction {
                    amount: "236k".into(),
                },
                TurnBlock::Compaction {
                    amount: String::new(),
                },
            ],
        );

        assert!(page.contains("<div class=\"compaction\">Compacted at 236k</div>\n<div class=\"compaction\">Compacted</div>\n"));
    }

    #[test]
    fn the_page_never_holds_a_script() {
        let page = page_of(Turn {
            answer: Some("Done.".into()),
            ..turn("Go.")
        });

        assert!(!page.contains("<script"));
    }

    fn numbered(prefix: &str, range: std::ops::RangeInclusive<usize>) -> String {
        range
            .map(|n| format!("{prefix}{n}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_paste_in_a_prompt_collapses_into_a_summary_that_opens_to_it() {
        let page = page_of(turn(
            "Look:\n<pasted_content id=\"1\">\nl1\nl2\nl3\n</pasted_content>",
        ));

        assert!(
            page.contains(
                "<div class=\"text\">Look:<details class=\"paste\"><summary>Pasted text · 3 lines</summary>\
                 <div class=\"pasted\">l1\nl2\nl3</div></details></div>"
            ),
            "{page}"
        );
        assert!(!page.contains("pasted_content"));
    }

    #[test]
    fn a_prompt_of_12_rows_shows_10_and_folds_2() {
        let page = page_of(turn(&numbered("p", 1..=12)));

        assert!(
            page.contains(&format!(
                "{}{}",
                numbered("p", 1..=10),
                fold_of("p11\np12", "2 lines")
            )),
            "{page}"
        );
    }

    fn fold_of(hidden: &str, count: &str) -> String {
        format!(
            "<div class=\"fold\"><div class=\"folded\">{hidden}</div><label><input type=\"checkbox\">\
             <span class=\"more\">Show more · {count}</span><span class=\"less\">Show less</span></label></div>"
        )
    }

    #[test]
    fn a_prompt_of_10_rows_is_not_folded() {
        let page = page_of(turn(&numbered("p", 1..=10)));

        assert!(!page.contains("class=\"fold\""));
    }

    #[test]
    fn a_paste_closed_with_the_id_repeated_is_still_a_paste_and_the_text_after_it_stays() {
        let page = page_of(turn(
            "Look:\n<pasted_content id=\"6aab\">\nl1\nl2\n</pasted_content id=\"6aab\">\nThanks",
        ));

        assert!(
            page.contains(
                "<div class=\"text\">Look:<details class=\"paste\"><summary>Pasted text · 2 lines</summary>\
                 <div class=\"pasted\">l1\nl2</div></details>Thanks</div>"
            ),
            "{page}"
        );
        assert!(!page.contains("pasted_content"));
    }

    #[test]
    fn an_answer_table_is_rendered_as_a_table() {
        let page = page_of(Turn {
            answer: Some("Results:\n| Test | Status |\n|---|:-:|\n| sync | **ok** |".into()),
            ..turn("Go.")
        });

        assert!(
            page.contains(
                "Results:<table class=\"md\"><thead><tr><th>Test</th><th class=\"center\">Status</th></tr></thead>\
                 <tbody><tr><td>sync</td><td class=\"center\"><strong>ok</strong></td></tr></tbody></table>"
            ),
            "{page}"
        );
    }

    #[test]
    fn a_table_typed_in_a_prompt_stays_text() {
        let page = page_of(turn("| a |\n|---|\n| 1 |"));

        assert!(
            page.contains("<div class=\"text\">| a |\n|---|\n| 1 |</div>"),
            "{page}"
        );
        assert!(!page.contains("<table"));
    }

    #[test]
    fn a_long_answer_keeps_its_first_30_and_last_30_rows_in_view() {
        let page = page_of(Turn {
            prompt: None,
            answer: Some(numbered("a", 1..=100)),
            ..turn("")
        });

        assert!(
            page.contains(&format!(
                "<div class=\"text\">{}{}{}</div>",
                numbered("a", 1..=30),
                fold_of(&numbered("a", 31..=70), "40 lines"),
                numbered("a", 71..=100)
            )),
            "{page}"
        );
    }

    #[test]
    fn a_long_aside_folds_like_an_answer() {
        let page = page_of(Turn {
            steps: vec![aside(&numbered("a", 1..=70))],
            ..turn("Go.")
        });

        assert!(
            page.contains("<span class=\"more\">Show more · 10 lines</span>"),
            "{page}"
        );
    }

    #[test]
    fn a_long_tool_result_keeps_its_first_10_and_last_5_rows_in_view() {
        let page = page_of(Turn {
            steps: vec![tool("Bash", "seq 20", &numbered("r", 1..=20))],
            ..turn("Go.")
        });

        assert!(
            page.contains(&format!(
                "<div class=\"result\">{}{}{}</div>",
                numbered("r", 1..=10),
                fold_of(&numbered("r", 11..=15), "5 lines"),
                numbered("r", 16..=20)
            )),
            "{page}"
        );
    }

    #[test]
    fn answers_and_asides_mark_up_inline_code_and_bold() {
        let page = page_of(Turn {
            steps: vec![aside("Use `ls` first")],
            answer: Some("Run `cargo test` and **check** it".into()),
            ..turn("Go.")
        });

        assert!(
            page.contains("<div class=\"text\">Run <code>cargo test</code> and <strong>check</strong> it</div>"),
            "{page}"
        );
        assert!(
            page.contains("<div class=\"text\">Use <code>ls</code> first</div>"),
            "{page}"
        );
    }

    #[test]
    fn a_prompt_keeps_its_backticks_and_stars() {
        let page = page_of(turn("Run `cargo test` and **check** it"));

        assert!(
            page.contains("<div class=\"text\">Run `cargo test` and **check** it</div>"),
            "{page}"
        );
        assert!(!page.contains("<code>") && !page.contains("<strong>"));
    }

    #[test]
    fn a_code_block_in_a_prompt_is_highlighted_without_its_fences() {
        let page = page_of(turn("Try:\n```rust\nfn main() {}\n```"));

        assert!(
            page.contains("<div class=\"text\">Try:<pre class=\"code\">"),
            "{page}"
        );
        assert!(page.contains("<span class=\"hl-keyword\">"), "{page}");
        assert!(!page.contains("```"));
    }

    #[test]
    fn a_code_block_in_an_answer_cannot_bring_a_script() {
        let page = page_of(Turn {
            answer: Some("```html\n<script>alert(1)</script>\n```".into()),
            ..turn("Go.")
        });

        assert!(page.contains("<pre class=\"code\">"), "{page}");
        assert!(!page.contains("<script"));
    }
}
