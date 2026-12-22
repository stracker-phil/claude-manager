# 0041. Debug screenshots are taken inside the app

## Status

Accepted (2026-11-17). Extends [0023](0023-debug-builds-carry-hooks-for-driving-the-app.md).
Confirmed 2026-12-22: `scripts/dev/launch.sh` and `scripts/dev/screenshot.sh` differ from the family templates on
purpose, because the templates can take the focus or need the window on screen.

## Context

Agents check the debug app while the owner keeps working. `screencapture` of a covered window comes out blank,
because WebKit stops painting it, so the screenshot script brought the debug app to the front for about a
minute: it took the owner's keyboard focus and switched the active Space.

## Decision

Debug builds answer `claude-manager dev snapshot <png> [--window <label>]`: the window's WKWebView renders
itself (`takeSnapshotWithConfiguration:`), AppKit draws the window's own (inactive) traffic lights into the
image, and the corners are rounded. With `CLAUDE_MANAGER_BACKGROUND=1` the windows also turn off WebKit's
occlusion detection (a private method, called only when it exists), so a covered page keeps running its
animation frames and sheets open. `scripts/dev/screenshot.sh` and `screens.sh` use it; no dev script activates
the app, and `launch.sh` refuses `CLAUDE_MANAGER_BACKGROUND=0` unless `CLAUDE_MANAGER_ALLOW_FOCUS=1`.

- Rejected: bringing the window forward to capture it; it takes the owner's focus and Space.
- Rejected: floating the window above everything without activating it; it still covers the owner's work.

## Consequences

- Screenshots show grey traffic lights, as a background window does, at the screen's pixel density.
- Release builds carry none of this; the private WebKit call is debug-only and guarded.
- Overlays (`screenshot.sh --overlay`) still use `screencapture` and must be on screen.
