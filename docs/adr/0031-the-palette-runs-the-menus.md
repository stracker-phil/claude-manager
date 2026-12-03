# 0031. The command palette runs the menus

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `palette-runs-the-menus`). Changed
2026-12-03: the palette component and its ranking come from Burrow (`@burrow/ui`: `Palette`, `ranked`), no longer a
copy of the sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

The prototype's palette was a floating panel with its own prefixes for projects, items and commands.

## Decision

⌘K opens an in-window palette that lists every enabled menu-bar item from the `MENUS` table (`menu_commands`), the
entries of the menus' lists and the Preview menu's checks, and Settings pages (`src/palette/commands.ts`). Ranked:
label starts with → a word starts with → every word → letters in order. Prefixes: `>` commands, `@` items (go to),
`:` projects; recently opened items rank first.

- Rejected: a separate palette list.
- Rejected: a floating palette window on a native layer.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- The palette and the menu bar can't disagree.
- Go To is the palette with a prefix, not another surface.
