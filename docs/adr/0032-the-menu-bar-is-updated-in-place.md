# 0032. The menu bar is updated in place

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `menu-bar-updated-in-place`). Changed
2026-12-03: planning and updating the bar come from Burrow (`burrow_tauri::menu::MenuBar`), no longer a copy of the
sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

Selection, mode and editing state change enabled and checked items all the time.

## Decision

The menu bar is built once and then updated item by item (enabled and checked states) through Burrow's `MenuBar`
(`src-tauri/src/menu/`). It is rebuilt only when its items or keys change, e.g. a rebound shortcut; the bar
remembers the plan it was built from and compares before rebuilding.

- Rejected: rebuilding on every state change (the prototype, debounced).
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- No menu-title flicker while moving around.
- Item ids must be stable across updates.
