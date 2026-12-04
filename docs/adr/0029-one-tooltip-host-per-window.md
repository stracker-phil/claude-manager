# 0029. One tooltip host per window

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `tooltip-host`). Changed 2026-12-03:
`TooltipHost` comes from Burrow (`@burrow/ui`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

The prototype explained terms with "?" glossary tooltips and showed shortcuts in action tips.

## Decision

One `TooltipHost` (`@burrow/ui`) per window takes over every `title`: after 450ms, instantly within 600ms of the
last, on keyboard focus and for ellipsized text; up to 420px. Tooltips end with the current binding: a control
names its menu command in `data-command`, and the host adds the key the native menu has
(`src/commands/useMenuKeys.ts` hands those to Burrow's `setMenuKeys`). Glossary explanations are tooltips on the term, not separate "?" buttons.

- Rejected: native `title`.
- Rejected: a `<Tooltip>` wrapper per control.
- Rejected: "?" buttons beside terms.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- One look and timing for every hint.
- No tooltip spells a key itself.
