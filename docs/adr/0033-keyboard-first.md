# 0033. Every action is reachable from the keyboard

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `keyboard-first`). Changed 2026-12-03:
Settings → Shortcuts, key parsing and the keybindings store come from Burrow (`@burrow/ui` `ShortcutsPage`,
`burrow_core::keys`, `burrow_core::keybindings`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

The prototype was keyboard-driven (⌘1–3 modes, ⌘[ ⌘] back and forward, ⌘E edit, ⌘P go to).

## Decision

Every action is a command with a menu item, a palette entry and a rebindable shortcut, one binding per command:
Settings → Shortcuts asks before taking a key another command holds, then moves it; rows are grouped by where the
key works; Reset shows only while a key differs from its default. Menus in Mac order (App, File, Edit, Item, View,
Go, Window, Help); Help has Open Log Folder and Show Data Folder. Bare keys never fire in text fields; plain
letters stay off menu items. `app:settings:<page>` deep-opens Settings.

- Rejected: shortcuts only as menu accelerators without a registry.
- Rejected: a conflict warning instead of a reassign.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- Shortcuts are data, testable and rebindable.
- Every new action needs its row in the menu table.
