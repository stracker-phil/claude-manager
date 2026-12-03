# 0038. The status bar shows the selection and key hints

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `status-bar`). Changed 2026-11-17: the bar
shows the selection and key hints, deviating from the catalog's rule that view facts stay with the view (ADR 0037).
Changed 2026-12-03: the earlier record of the environment-only bar is folded into this one.

## Context

The status bar first held app-wide facts only (the environment's every-session cost, the warning tone, scanning)
and kept the selection's cost in the list and detail. The approved prototype (ADR 0037) shows the selection there:
the selected item, import, file or source on the left with what it costs, the environment's total with its share of
the context window on the right, and hints for the main keys. With two-line rows and the detail's head, the
selection's facts are easy to miss; one line at the bottom answers "what does this cost" for any selection.

## Decision

The ~32px status bar under the content keeps the environment's every-session total (≈, the preview change, the
warning tone above the threshold from Settings, scanning progress) on the right, with "· N% of context". On the
left it shows a one-line summary of the selection, built in Rust (`selection_summary`, `list::summary`, ADR 0001):
an item with its every-session cost and "+x when used" or "+x in its own context", a CLAUDE.md file with "(+x
imported)", an import, a file with its location, a source or type with its total and count. Between them, key hints
from the menu table (`status_hints`: ⌘P Go to, ⌘F Search, ⌘K Commands, ⇧⌘K Shortcuts) that fold away first when the
window narrows, then the summary truncates. Details are tooltips; the empty bar drags the window.

- Rejected: the status bar for environment facts only (2026-11-16 to 2026-11-17); the approved prototype puts the
  selection's cost there, where it stays visible.
- Rejected: no status bar.
- Rejected: the summary computed in the page.

## Consequences

- The selection's cost shows even while the detail scrolls or the sidebar is hidden.
- The words in the summary match the list and the detail ("in its own context" for agents).
