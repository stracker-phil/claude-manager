# 0034. Settings is its own window with a search over every row

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `settings-window`). Changed 2026-12-03:
the window and its page list, search and rows come from Burrow (`burrow_tauri::settings_window`, `@burrow/ui`
`SettingsWindow`), no longer a copy of the sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

The prototype's Settings window held Appearance, Claude Code (terminal), profiles, budget, schema and automation
pages.

## Decision

Settings is a window (label `settings`, ~880×720, min 760×560) in System Settings layout: a 190px page list with a
drag strip and a search field that finds every row (drift-tested index, two-line hits, an accent wash on the found
row). Changes apply at once; Rust broadcasts `settings_changed`. Pages: General (profiles and projects to offer,
cost warning threshold), Claude Code (terminal app), Appearance, Shortcuts, Status, About, Privacy & Data.

- Rejected: a modal sheet.
- Rejected: Settings as a view of the main window.
- Rejected: searching page titles only.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- Settings can stay open beside the main window.
- Every row has an anchor and an index entry, or a test fails.
