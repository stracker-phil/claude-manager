# 0030. Context menus and pop-up buttons are drawn in the page

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `menus-in-the-page`); reference
implementation: Taskboard ADR 0034.

## Context

Rows have context menus (edit, duplicate, move, rename, convert, reveal, copy path) and the toolbar has the
project and profile pop-up buttons.

## Decision

One in-app menu component draws every context menu and pop-up button: a store slice holds the open menu,
`MenuHost` (once per window) draws it, `openMenu` / `openContextMenu` open it, with macOS placement, keys,
submenus, focus return and ARIA roles. Long lists (projects) get a search field. The menu bar stays native.

- Rejected: native NSMenus for context menus (the prototype).
- Rejected: `<select>`.

## Consequences

- Menus follow the palettes and are testable.
- The ⋯ menu and the context menu are built from one item list.
