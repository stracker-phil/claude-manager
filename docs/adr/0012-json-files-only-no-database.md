# 0012. App data is JSON files; Claude Code's files stay where they are

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `storage`); reference implementation:
Daybook ADR 0012.

## Context

The owner's data is Claude Code's own files, read in place. What the app keeps itself is small: settings,
recent projects and profiles, UI state, cached cost estimates and the edit history.

## Decision

App data lives in `~/Library/Application Support/<identifier>/` (files 0600 in a 0700 dir) as JSON files
through `JsonStore`: `settings.json`, `keybindings.json`, `recents.json`, `ui.json`, `cost-cache.json`, and
`history/` with one file per applied change. Claude Code's files are never copied into the app's store except
as the before-content in `history/`. No database until rows or queries demand one.

- Rejected: SQLite through rusqlite (no rows or queries that need it).
- Rejected: SQLite through sqlx.
- Rejected: mirroring Claude Code's files into a local index.

## Consequences

- Nothing to migrate; a store is readable by hand.
- A full-text search across items, if it comes, is built in memory from the scan first.
