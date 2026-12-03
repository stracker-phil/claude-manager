# 0046. Exported pages fold long text, color code and render tables when they are written

## Status

Accepted (2026-11-20). Changed 2026-11-20: a fold closes again (a checkbox label after the text instead of
`<details>`), and Markdown tables render as tables. Changed 2026-12-03: the earlier record of the folds and the
colors is folded into this one.

## Context

A shared session reads like a console, but long prompts, pasted logs and long answers bury the flow, and Claude's
Markdown signs (backticks, `**`, code fences, table pipes) read as noise in a console look. The HTML page has no
scripts ([ADR 0044](0044-session-exports-are-written-where-the-owner-chooses.md)) and the app has no network code
([ADR 0016](0016-claude-manager-has-no-network-code.md)), so nothing can be fetched or run when the page opens.

## Decision

The export shapes text before it renders (`sessions/export/text.rs`): a paste counts as one row, a prompt shows its
first 10 rows, an answer its first and last 30 lines, a tool result its first 10 and last 5. In the HTML page
(`export/html/`):

- A fold is a hidden checkbox inside the label that follows the folded text (`lines.rs`, `folded`); CSS shows the
  text and swaps "Show more · N lines" for "Show less" while the box is checked (`:has()`). No scripts, no ids.
- A paste is a closed `<details>` naming its size; its summary comes first and closes it again.
- Claude's inline code, bold and headings are marked up without their signs (`lines.rs`). A Markdown table (a
  header row, a delimiter row, then rows starting with `|`) renders as an HTML table with its columns' alignment
  and inline markup in its cells (`table.rs`); it folds as one line.
- Code blocks lose their fences and are colored when the page is written, with the `syntect` grammars bundled in
  the app (`highlight.rs`): each token gets a class by its kind, and the page's own palette colors the classes in
  light and dark.

The card has no way to open anything, so it prints a paste as one line, a fold as `⋯ N more lines` and tables as
typed; Markdown keeps every line and wraps a paste in `<details>`.

- Rejected: a `<details>` fold whose summary hides itself once opened (2026-11-20); a "Show less" could not follow
  the text, and an opened fold stayed open.
- Rejected: a script for the toggle, or a highlighting script from a CDN; the page would run code or need the
  network.
- Rejected: a hand-written tokenizer; every language's corner cases would be ours to keep.
- Rejected: inline colors per token from a theme; classes let the page switch with the reader's appearance.

## Consequences

- The app carries the grammars (a few MB); TypeScript is colored with the JavaScript grammar, and a language
  without a bundled grammar stays plain.
- Browsers without `:has()` show folds closed with no way to open them; every current browser has it.
- The thresholds are constants in `text.rs`; the preview shows what they leave in view.
