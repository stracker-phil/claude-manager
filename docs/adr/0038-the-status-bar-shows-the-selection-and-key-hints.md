# 0038. The status bar shows the selection and key hints

## Status

Accepted (2026-11-17). Supersedes [0036](0036-a-status-bar-for-environment-facts.md). Deviates from the family
catalog's `status-bar` rule ("view facts stay with the view") under ADR 0037; implemented in a later plan step.

## Context

ADR 0036 kept the selection's cost out of the status bar. The approved prototype (ADR 0037) shows it there: the
selected item, import, file or source on the left with what it costs, the environment's total with its share of
the context window on the right, and hints for the main keys. With two-line rows and the detail's head, the
selection's facts are easy to miss; one line at the bottom answers "what does this cost" for any selection.

## Decision

The ~32px status bar under the content keeps the environment's every-session total (≈, the preview change, the
warning tone above the threshold, scanning progress) on the right, now with "· N% of context". On the left it
shows a one-line summary of the selection, built in Rust (`selection_summary`, ADR 0001): an item with its
every-session cost and "+x when used" or "+x in its own context", a CLAUDE.md file with "(+x imported)", an
import, a file with its location, a source or type with its total and count. Between them, key hints (⌘P Go to,
⌘F Search, ⌘K Commands, ⇧⌘K Shortcuts) that fold away first when the window narrows, then the summary truncates.

- Rejected: the status bar for environment facts only (ADR 0036).
- Rejected: the summary computed in the page.

## Consequences

- The selection's cost shows even while the detail scrolls or the sidebar is hidden.
- The words in the summary match the list and the detail ("in its own context" for agents).
