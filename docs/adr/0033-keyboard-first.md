# 0033. Every action is reachable from the keyboard

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `keyboard-first`); reference
implementation: TimeTracker ADR 0050 and Launcher ADR 0045.

## Context

The prototype was keyboard-driven (⌘1–3 modes, ⌘[ ⌘] back and forward, ⌘E edit, ⌘P go to).

## Decision

Every action is a command with a menu item, a palette entry and a rebindable shortcut, one binding per
command: Settings → Shortcuts asks before taking a key another command holds, then moves it; rows are grouped
by where the key works; Reset shows only while a key differs from its default. Menus in Mac order (App, File,
Edit, Item, View, Go, Window, Help); Help has Open Log Folder and Show Data Folder. Bare keys never fire in
text fields; plain letters stay off menu items. `app:settings:<page>` deep-opens Settings.

- Rejected: shortcuts only as menu accelerators without a registry.
- Rejected: a conflict warning instead of a reassign.

## Consequences

- Shortcuts are data, testable and rebindable.
- Every new action needs its row in the menu table.
