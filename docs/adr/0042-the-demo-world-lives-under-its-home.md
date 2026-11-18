# 0042. The demo world lives under its home

## Status

Accepted (2026-11-18). Extends [0022](0022-the-debug-build-is-a-separate-app-on-demo-data.md).

## Context

The app shows every path with the home folder written as `~` (`claude_paths::tildify`, with the home of
`ClaudePaths`). In the debug build that home is the demo world's `home/`, but the projects, the lint-helpers
plugin and the managed settings sat beside it in the world's root, and memory folders are named after the
project's absolute path. So the title bar, detail paths, file lists and memory folders showed the debug data
folder under the real home folder: the owner's user name and bundle identifier. `screens.sh` rewrote that text
in the page before each shot, which hid the leak from screenshots but not from the app.

## Decision

Every part of the demo world lives under its home, so the one home the app tildifies with already covers it:
`ClaudePaths::demo(root)` is `in_world(root)` with the managed settings at their macOS place inside the home
(`~/Library/Application Support/ClaudeCode`), and `DemoWorld` puts the projects in `~/Projects` and the
lint-helpers plugin in `~/Developer`. In a made-up world the root stands in for `/` when a project's memory
folder is named (`encode_project`), so `~/.claude/projects/-home-Projects-northwind-notes` never carries the
folder the world lives in. The managed and parent-folder CLAUDE.md files name themselves by their tildified
path. Release builds and `CLAUDE_MANAGER_REAL_CLAUDE=1` use the real home and real names.
`screens.sh` no longer rewrites the page.

- Rejected: a separate display home passed to every `tildify` call; the home is chosen once in `ClaudePaths`.
- Rejected: moving the demo world out of the data folder to a neutral absolute path; it would leave the debug
  build's own folder (ADR 0022) and outlive `dev seed`.
- Rejected: rewriting the page's text before a screenshot; the app itself still showed the real path.

## Consequences

- Every path the debug app shows starts with `~` or is a demo value.
- The demo's managed settings read `~/Library/Application Support/ClaudeCode`, not the system folder.
- A new part of the demo world goes under its home.
