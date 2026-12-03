# 0023. Debug builds carry hooks for driving the app

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `debug-hooks`). Changed 2026-12-03: the
window frame, background launch and `eval` hooks come from Burrow (`burrow_tauri::dev`), no longer a copy of the
sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

Agents and the owner check changes in the running debug app without it stealing focus.

## Decision

Debug-only hooks (`#[cfg(debug_assertions)]`, `src-tauri/src/dev.rs` over `burrow_tauri::dev`):
`CLAUDE_MANAGER_WINDOW_FRAME`, `CLAUDE_MANAGER_BACKGROUND=1`, `eval` over the socket (`@<label>` targets a window),
the demo-source switches; the zustand store on `window.claudeManager` with `VITE_DEV_HOOKS=1`. Scripts drive the
app without focus: `scripts/dev/launch.sh`, `js.sh`, `screenshot.sh`, `e2e.sh`, `screenshot-looks.sh` and a
README-screenshot script. Never AppleScript clicks or keystrokes; never `open`.

- Rejected: driving the app with AppleScript.
- Rejected: a test-only build flavor.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- Every UI step can be checked headlessly.
- A new view gets its checks in `e2e.sh` and the screenshot script.
