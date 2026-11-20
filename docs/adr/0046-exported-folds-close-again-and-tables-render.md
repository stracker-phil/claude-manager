# 0046. Exported folds close again, and tables render as tables

## Status

Accepted (2026-11-20). Supersedes the fold markup of [ADR 0045](0045-exported-pages-fold-long-text-and-color-code-when-written.md).

## Context

ADR 0045 folded long text behind `<details>` whose summary hid itself once opened: a summary must come first, so
a "Show less" could not follow the text it opened, and an opened fold stayed open. Claude's answers also bring
Markdown tables, which read as rows of pipes in the console look.

## Decision

A fold is a hidden checkbox inside the label that follows the folded text (`export/html/lines.rs`, `folded`);
CSS shows the text and swaps "Show more · N lines" for "Show less" while the box is checked (`:has()`). The page
still has no scripts and needs no ids. Pastes keep `<details>`: their summary comes first and closes them again.
A Markdown table in Claude's text (a header row, a delimiter row, then rows starting with `|`) renders as an HTML
table with its columns' alignment and inline markup in its cells; it folds as one line.

- Rejected: a script for the toggle; the page stays script-free (ADR 0044).
- Rejected: a flex `<details>` that moves its summary below the text; browsers lay out `<details>` differently.

## Consequences

- Browsers without `:has()` show folds closed with no way to open them; every current browser has it.
- The card and Markdown are unchanged: the card prints tables as typed.
