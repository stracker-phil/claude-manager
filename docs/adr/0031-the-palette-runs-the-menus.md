# 0031. The command palette runs the menus

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `palette-runs-the-menus`); reference
implementation: Taskboard ADR 0043.

## Context

The prototype's palette was a floating panel with its own prefixes for projects, items and commands.

## Decision

⌘K opens an in-window palette that lists every enabled menu-bar item from the `MENUS` table (`menu_commands`),
the menus components offer while on screen (`usePaletteMenu`) and Settings pages. Ranked: label starts with →
a word starts with → every word → letters in order. Prefixes: `>` commands, `@` items (go to), `:` projects;
recently opened items rank first.

- Rejected: a separate palette list.
- Rejected: a floating palette window on a native layer.

## Consequences

- The palette and the menu bar can't disagree.
- Go To is the palette with a prefix, not another surface.
