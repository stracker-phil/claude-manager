# 0023. Debug builds carry hooks for driving the app

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `debug-hooks`); reference implementation:
Taskboard ADR 0011. Changed 2026-12-03: the window frame, background launch and `eval` hooks come from Burrow
(`burrow_tauri::dev`), no longer a copy of the sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

Agents and the owner check changes in the running debug app without it stealing focus.

## Decision

Debug-only hooks (`#[cfg(debug_assertions)]`, `src-tauri/src/dev/`): `CLAUDE_MANAGER_WINDOW_FRAME`,
`CLAUDE_MANAGER_BACKGROUND=1`, `eval` over the socket (`@<label>` targets a window), the demo-source switches;
the zustand store on `window.claudeManager` with `VITE_DEV_HOOKS=1`. Scripts drive the app without focus:
`scripts/dev/launch.sh`, `js.sh`, `screenshot.sh`, `e2e.sh`, `screenshot-looks.sh` and a README-screenshot
script. Never AppleScript clicks or keystrokes; never `open`.

- Rejected: driving the app with AppleScript.
- Rejected: a test-only build flavor.

## Consequences

- Every UI step can be checked headlessly.
- `e2e.sh` and the screenshot script are adapted when the main window is built.
