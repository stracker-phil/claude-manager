# 0032. The menu bar is updated in place

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `menu-bar-updated-in-place`); reference
implementation: Taskboard `src-tauri/src/menu/place.rs` (no ADR there; commit "Switch views instantly; update menus
in place"). Changed 2026-12-03: planning and updating the bar come from Burrow (`burrow_tauri::menu::MenuBar`), no
longer a copy of the sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

Selection, mode and editing state change enabled and checked items all the time.

## Decision

The menu bar is built once and then updated item by item (`set_enabled`, `set_checked`). It is rebuilt
(`set_menu`) only when its items or keys change, e.g. a rebound shortcut; the app remembers what the shown bar
was built from and compares before rebuilding.

- Rejected: rebuilding on every state change (the prototype, debounced).

## Consequences

- No menu-title flicker while moving around.
- Item ids must be stable across updates.
