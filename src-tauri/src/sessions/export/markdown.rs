//! A shared session as Markdown: prompts as quotes, the activity line in italics, steps as a list, answers as
//! Claude wrote them.

use super::Heading;
use crate::sessions::transcript::TranscriptEntry;
use crate::sessions::turns::{Turn, TurnBlock};

pub fn render(heading: &Heading, blocks: &[TurnBlock]) -> String {
    let mut parts = vec![format!("# {}", heading.title)];
    if !heading.meta.is_empty() {
        parts.push(heading.meta.clone());
    }
    for block in blocks {
        match block {
            TurnBlock::Turn(turn) => {
                parts.push("---".into());
                parts.extend(turn_parts(turn));
            }
            TurnBlock::Compaction { amount } => parts.push(match amount.as_str() {
                "" => "*Compacted*".into(),
                amount => format!("*Compacted at {amount}*"),
            }),
        }
    }
    parts.join("\n\n") + "\n"
}

fn turn_parts(turn: &Turn) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(prompt) = &turn.prompt {
        parts.push(quoted(&format!("**❯** {prompt}")));
    }
    if !turn.activity.is_empty() {
        parts.push(format!("*{}*", turn.activity));
    }
    if !turn.steps.is_empty() {
        parts.push(turn.steps.iter().map(step).collect::<Vec<_>>().join("\n"));
    }
    if let Some(answer) = &turn.answer {
        parts.push(answer.clone());
    }
    parts
}

fn quoted(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One list item; continuation lines are indented to stay in it.
fn step(entry: &TranscriptEntry) -> String {
    let item = match entry {
        TranscriptEntry::Tool {
            name,
            summary,
            result,
        } => {
            let mut item = format!("**{name}**");
            if !summary.is_empty() {
                item.push(' ');
                item.push_str(&code_span(summary));
            }
            if !result.is_empty() {
                item.push_str(&format!("\n{}", fenced(result)));
            }
            item
        }
        TranscriptEntry::Answer { text, .. } | TranscriptEntry::Prompt { text, .. } => text.clone(),
        TranscriptEntry::Compaction { .. } => String::new(),
    };
    format!("- {}", item.replace('\n', "\n  "))
}

fn longest_backtick_run(text: &str) -> usize {
    text.split(|c| c != '`').map(str::len).max().unwrap_or(0)
}

/// A backtick fence longer than any run in `text`, at least `min_run + 1` long.
fn fence(text: &str, min_run: usize) -> String {
    "`".repeat(longest_backtick_run(text).max(min_run) + 1)
}

/// `text` as inline code, its backticks kept by a longer fence.
fn code_span(text: &str) -> String {
    let fence = fence(text, 0);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

fn fenced(text: &str) -> String {
    let fence = fence(text, 2);
    format!("{fence}\n{text}\n{fence}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::export::tests::{aside, heading, tool, turn};

    fn render_turn(turn: Turn) -> String {
        render(
            &heading("Fix it", "Nov 16, 2026 · claude-opus-5-5"),
            &[TurnBlock::Turn(turn)],
        )
    }

    #[test]
    fn a_session_is_a_title_a_meta_line_and_turns_after_a_rule() {
        let text = render_turn(Turn {
            activity: "Read 1 file".into(),
            answer: Some("Done.".into()),
            ..turn("Fix it.")
        });

        assert_eq!(
            text,
            "# Fix it\n\nNov 16, 2026 · claude-opus-5-5\n\n---\n\n> **❯** Fix it.\n\n*Read 1 file*\n\nDone.\n"
        );
    }

    #[test]
    fn an_empty_meta_line_is_left_out() {
        assert_eq!(render(&heading("Fix it", ""), &[]), "# Fix it\n");
    }

    #[test]
    fn every_line_of_a_multi_line_prompt_is_quoted() {
        let text = render_turn(turn("First line\n\nThird line"));

        assert!(
            text.ends_with("> **❯** First line\n>\n> Third line\n"),
            "{text}"
        );
    }

    #[test]
    fn a_turn_without_a_prompt_starts_with_the_rule_and_its_answer() {
        let text = render(
            &heading("Fix it", ""),
            &[TurnBlock::Turn(Turn {
                prompt: None,
                answer: Some("Carrying on.".into()),
                ..turn("")
            })],
        );

        assert_eq!(text, "# Fix it\n\n---\n\nCarrying on.\n");
    }

    #[test]
    fn steps_are_list_items_and_continuation_lines_stay_inside_them() {
        let text = render_turn(Turn {
            steps: vec![
                tool("Read", "src/a.ts", ""),
                tool("Bash", "", ""),
                aside("Looking.\nStill looking."),
            ],
            ..turn("Go.")
        });

        assert!(
            text.ends_with("- **Read** `src/a.ts`\n- **Bash**\n- Looking.\n  Still looking.\n"),
            "{text}"
        );
    }

    #[test]
    fn a_tool_summary_with_backticks_gets_a_longer_fence() {
        let text = render_turn(Turn {
            steps: vec![
                tool("Bash", "echo `date`", ""),
                tool("Bash", "echo ``x`` done", ""),
            ],
            ..turn("Go.")
        });

        assert!(
            text.ends_with("- **Bash** `` echo `date` ``\n- **Bash** ```echo ``x`` done```\n"),
            "{text}"
        );
    }

    #[test]
    fn a_result_is_fenced_longer_than_any_backtick_run_inside_it() {
        let plain = render_turn(Turn {
            steps: vec![tool("Bash", "ls", "a\nb")],
            ..turn("Go.")
        });
        let fenced = render_turn(Turn {
            steps: vec![tool("Bash", "cat notes.md", "```\ncode\n```")],
            ..turn("Go.")
        });

        assert!(
            plain.ends_with("- **Bash** `ls`\n  ```\n  a\n  b\n  ```\n"),
            "{plain}"
        );
        assert!(
            fenced.ends_with("- **Bash** `cat notes.md`\n  ````\n  ```\n  code\n  ```\n  ````\n"),
            "{fenced}"
        );
    }

    #[test]
    fn a_compaction_says_what_the_context_held() {
        let text = render(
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

        assert_eq!(text, "# Fix it\n\n*Compacted at 236k*\n\n*Compacted*\n");
    }

    #[test]
    fn the_text_ends_with_one_newline() {
        let text = render_turn(Turn {
            answer: Some("Done.".into()),
            ..turn("Go.")
        });

        assert!(text.ends_with("Done.\n") && !text.ends_with("\n\n"));
    }
}
