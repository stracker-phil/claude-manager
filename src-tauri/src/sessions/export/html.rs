//! A shared session as one self-contained HTML page in a console look: inline CSS, no scripts, light and dark.

use super::Heading;
use crate::sessions::transcript::TranscriptEntry;
use crate::sessions::turns::{Turn, TurnBlock};

/// The page's look. Its own palette: the file is read outside the app.
const STYLE: &str = r#"
:root { color-scheme: light dark; --bg: #f4f4f2; --card: #ffffff; --bar: #e9e9e6; --text: #1f2328; --muted: #6e7781;
  --prompt: #0a7d5a; --mark: #b35900; --line: #d8d8d4; --result: #f2f2ef; }
@media (prefers-color-scheme: dark) {
  :root { --bg: #111214; --card: #1b1d21; --bar: #24272c; --text: #e6e6e3; --muted: #8b929b;
    --prompt: #4fd1a5; --mark: #f0a35c; --line: #2f333a; --result: #15171a; }
}
* { box-sizing: border-box; }
body { margin: 0; padding: 32px 16px; background: var(--bg); color: var(--text);
  font: 13px/1.55 ui-monospace, "SF Mono", Menlo, Consolas, monospace; }
.console { max-width: 920px; margin: 0 auto; border: 1px solid var(--line); border-radius: 10px; background: var(--card);
  overflow: hidden; box-shadow: 0 8px 30px rgb(0 0 0 / 0.12); }
.bar { display: flex; align-items: center; gap: 8px; padding: 10px 14px; background: var(--bar);
  border-bottom: 1px solid var(--line); }
.dot { width: 11px; height: 11px; border-radius: 50%; background: var(--line); }
.title { margin-left: 8px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { margin-left: auto; color: var(--muted); white-space: nowrap; }
.screen { padding: 18px 20px 22px; }
.turn + .turn, .compaction + .turn, .turn + .compaction { margin-top: 18px; }
.row { display: flex; gap: 10px; }
.row + .row { margin-top: 6px; }
.mark { flex: none; width: 1ch; }
.text { min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
.prompt .mark, .prompt .text { color: var(--prompt); font-weight: 600; }
.answer .mark, .tool .mark { color: var(--mark); }
.activity, .aside { color: var(--muted); }
.tool b { font-weight: 600; }
.result { margin: 4px 0 0 calc(1ch + 10px); padding: 8px 10px; border-radius: 6px; background: var(--result);
  color: var(--muted); white-space: pre-wrap; overflow-wrap: anywhere; }
.compaction { display: flex; align-items: center; gap: 10px; color: var(--muted); }
.compaction::before, .compaction::after { content: ""; flex: 1; border-top: 1px dashed var(--line); }
"#;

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
         <style>{STYLE}</style>\n</head>\n<body>\n<main class=\"console\">\n\
         <header class=\"bar\"><span class=\"dot\"></span><span class=\"dot\"></span><span class=\"dot\"></span>\
         <span class=\"title\">{title}</span><span class=\"meta\">{}</span></header>\n\
         <div class=\"screen\">\n{screen}</div>\n</main>\n</body>\n</html>\n",
        escape(&heading.meta)
    )
}

fn turn_html(turn: &Turn) -> String {
    let mut rows = String::new();
    if let Some(prompt) = &turn.prompt {
        rows.push_str(&row("prompt", "❯", &escape(prompt)));
    }
    if !turn.activity.is_empty() {
        rows.push_str(&row("activity", "⎿", &escape(&turn.activity)));
    }
    for step in &turn.steps {
        rows.push_str(&step_html(step));
    }
    if let Some(answer) = &turn.answer {
        rows.push_str(&row("answer", "⏺", &escape(answer)));
    }
    format!("<section class=\"turn\">\n{rows}</section>\n")
}

fn step_html(step: &TranscriptEntry) -> String {
    match step {
        TranscriptEntry::Tool {
            name,
            summary,
            result,
        } => {
            let call = if summary.is_empty() {
                format!("<b>{}</b>", escape(name))
            } else {
                format!("<b>{}</b>({})", escape(name), escape(summary))
            };
            let mut html = row("tool", "⏺", &call);
            if !result.is_empty() {
                html.push_str(&format!("<div class=\"result\">{}</div>\n", escape(result)));
            }
            html
        }
        TranscriptEntry::Answer { text, .. } => row("aside", "⏺", &escape(text)),
        TranscriptEntry::Prompt { .. } | TranscriptEntry::Compaction { .. } => String::new(),
    }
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

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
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
}
