# 0035. A Dock app that keeps running when its window closes

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `closing-keeps-running`).

## Context

Claude Manager is opened when the owner works on a Claude Code setup; it doesn't need a tray presence. The
prototype was a regular Dock app.

## Decision

Closing a window (red button, ⌘W) hides it; only Quit ends the app; `RunEvent::ExitRequested` without a code is
ignored. Windows are declared `visible: false` and shown by Rust. No tray; the Dock icon, `show` or `focus` brings
the window back. Launch requests wait in Burrow's `PageLaunches` (`src-tauri/src/launch.rs`) until the page listens
(`launch_listen`), then arrive as `launch` events (`useLaunchEvents`).

- Rejected: a menu-bar app with a tray icon and launch at login.
- Rejected: quitting on last window close.

## Consequences

- The CLI answers instantly while the app runs.
- No global shortcut, so `global-shortcuts-release-only` does not apply.
