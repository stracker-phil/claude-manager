# 0008. Commands live in a Rust bus

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `commands-in-rust`). Changed 2026-12-03:
the bus comes from Burrow (`burrow_core::bus`), the menu bar from `burrow_tauri::menu` and the page registry and
key routing from `@burrow/ui`, no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

In the prototype the page built the menu model and handled most commands in one switch; the backend forwarded ids
to the page and queued them while it loaded. Commands from the CLI had to wait for the page, and enabled states
were computed in two places.

## Decision

App-level actions are commands of one Rust bus (`src-tauri/src/bus/`): colon ids with prefix families
(`project:open`, `profile:select:<folder>`, `preview:include:<source>`, `claude:launch`, `environment:reload`,
`app:settings:<page>`), title, help, enabled/checked checks and a handler; Burrow's `CommandBus<H, E>`, fitted in
`bus/app.rs`, is testable without Tauri. The menu bar, shortcuts, palette and CLI (`claude-manager command <id>`)
run them by id. The page keeps a registry only for in-window keys (`page:<id>` → `page_command` event, e.g.
`page:item.edit`), rebindable in Settings → Shortcuts. A link (`claude-manager://…`) only brings the window forward
(`listen_for_links` in `app.rs`).

- Rejected: a handler wired per surface.
- Rejected: the page owning the menu model (the prototype).
- Rejected: moving page-only logic such as focus or disclosure state into Rust.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- One place decides whether an action can run; the menu bar, palette and CLI can't drift.
- Actions work with the window hidden.
