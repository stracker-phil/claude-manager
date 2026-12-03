# 0005. Panics unwind, so a bug fails one command

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `panics-unwind`). Changed 2026-12-03: the
poison-tolerant lock helpers come from Burrow (`burrow_core::lock`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

Claude Manager stays open beside Claude Code sessions all day and scans folders it does not control; a malformed
plugin manifest or an odd file must not take the app down.

## Decision

The release profile keeps `panic = "unwind"`. Locks go through the poison-tolerant `MutexExt` / `RwLockExt` in
`burrow_core::lock` (re-exported as `crate::lock`); stores change a copy and swap it in after the save; a reachable
`unwrap()` becomes an `AppError`; the file watcher and other long-running tasks are supervised and restarted.

- Rejected: `panic = "abort"` (the Tauri template default).
- Rejected: manual `catch_unwind` around commands.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- One broken file fails one scan or command, logged, not the app.
- Every new background task needs a supervisor.
