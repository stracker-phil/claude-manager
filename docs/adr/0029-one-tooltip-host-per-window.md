# 0029. One tooltip host per window

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `tooltip-host`); reference
implementation: TimeTracker ADR 0052.

## Context

The prototype explained terms with "?" glossary tooltips and showed shortcuts in action tips.

## Decision

One `TooltipHost` per window takes over every `title`: after 450ms, instantly within 600ms of the last, on
keyboard focus and for ellipsized text; up to 420px. Tooltips end with the current binding from
`useShortcuts`. Glossary explanations are tooltips on the term, not separate "?" buttons.

- Rejected: native `title`.
- Rejected: a `<Tooltip>` wrapper per control.
- Rejected: "?" buttons beside terms.

## Consequences

- One look and timing for every hint.
- No tooltip spells a key itself.
