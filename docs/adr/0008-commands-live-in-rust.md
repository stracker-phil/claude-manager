# 0008. Commands live in a Rust bus

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `commands-in-rust`); reference
implementation: Taskboard ADR 0012 (Daybook ADR 0017 and `docs/commands.md` are the most complete). Changed
2026-12-03: the bus comes from Burrow (`burrow_core::bus`), the menu bar from `burrow_tauri::menu` and the page
registry and key routing from `@burrow/ui`, no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

In the prototype the page built the menu model and handled most commands in one switch; the backend forwarded
ids to the page and queued them while it loaded. Commands from the CLI had to wait for the page, and enabled
states were computed in two places.

## Decision

App-level actions are commands of one Rust bus (`src-tauri/src/bus/`): colon ids with prefix families
(`view:mode:sources`, `item:new`, `item:edit`, `env:project:open`, `claude:launch`, `app:settings:<page>`),
title, help, enabled/checked checks and a handler; `CommandBus<H, E>` (Burrow's `bus` since v0.3) is testable without Tauri. The menu
bar, shortcuts, palette, CLI and links run them by id. The page keeps a registry only for in-window keys
(`page:<id>` → `page_command` event), rebindable in Settings → Shortcuts. Links run an allowlist of ids.

- Rejected: a handler wired per surface.
- Rejected: the page owning the menu model (the prototype).
- Rejected: moving page-only logic such as focus or disclosure state into Rust.

## Consequences

- One place decides whether an action can run; the menu bar, palette and CLI can't drift.
- Actions work with the window hidden.
