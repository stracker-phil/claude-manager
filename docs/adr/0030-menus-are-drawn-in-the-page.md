# 0030. Context menus and pop-up buttons are drawn in the page

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `menus-in-the-page`). Changed 2026-12-03:
the menu, its host and `PopUpButton` come from Burrow (`@burrow/ui`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

Rows have context menus (edit, duplicate, move, rename, convert, reveal, copy path) and the toolbar has the project
and profile pop-up buttons.

## Decision

One in-app menu component draws every context menu and pop-up button: Burrow's menu state holds the open menu,
`MenuHost` (once per window) draws it, `openMenu` / `openContextMenu` open it (all `@burrow/ui`), with macOS
placement, keys, submenus, focus return and ARIA roles. Long lists (projects) get a search field. The menu bar
stays native.

- Rejected: native NSMenus for context menus (the prototype).
- Rejected: `<select>`.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- Menus follow the palettes and are testable.
- The ⋯ menu and the context menu are built from one item list.
