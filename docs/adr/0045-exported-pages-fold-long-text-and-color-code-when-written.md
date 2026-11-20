# 0045. Exported pages fold long text and color code when they are written

## Status

Accepted (2026-11-20).

## Context

A shared session reads like a console, but long prompts, pasted logs and long answers bury the flow, and Claude's
Markdown signs (backticks, `**`, code fences) read as noise in a console look. The HTML page has no scripts
([ADR 0044](0044-session-exports-are-written-where-the-owner-chooses.md)) and the app has no network code
([ADR 0016](0016-claude-manager-has-no-network-code.md)), so nothing can be fetched or run when the page opens.

## Decision

The export shapes text before it renders (`sessions/export/text.rs`): a paste (`<pasted_content …>…</pasted_content>`)
counts as one row, a prompt shows its first 10 rows, an answer its first and last 30 lines, a tool result its first
10 and last 5. The HTML page folds the rest behind `<details>` that open in place, shows each paste as a closed
`<details>` naming its size, and marks up Claude's inline code, bold and headings without their signs
(`export/html/lines.rs`). Code blocks lose their fences and are colored when the page is written, with the
`syntect` grammars bundled in the app (`export/html/highlight.rs`): each token gets a class by its kind, and the
page's own palette colors the classes in light and dark. The card has no way to open anything, so it prints a
paste as one line and a fold as `⋯ N more lines`; Markdown keeps every line and wraps a paste in `<details>`.

- Rejected: a highlighting script from a CDN; the page would need the network and run code.
- Rejected: a hand-written tokenizer; every language's corner cases would be ours to keep.
- Rejected: inline colors per token from a theme; classes let the page switch with the reader's appearance.

## Consequences

- The app carries the grammars (a few MB); TypeScript is colored with the JavaScript grammar, and a language
  without a bundled grammar stays plain.
- The thresholds are constants in `text.rs`; the preview shows what they leave in view.
