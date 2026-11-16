# 0007. App data and Claude Code's files each have exactly one write path

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `one-write-path`); reference
implementation: Daybook ADR 0015 (files the owner also edits) and Taskboard ADR 0019 (app data).

## Context

Claude Manager writes two kinds of data: its own JSON stores (settings, recents, UI state, edit history) and
Claude Code's files (CLAUDE.md, rules, skills, agents, output styles, settings.json), which the owner also
edits in other editors and Claude Code itself may rewrite while the app is open.

## Decision

Every change to the app's own data goes through `JsonStore` writes owned by one module per store. Every change
to a Claude Code file goes through one writer (`edits::writer::FileWriter`): it serializes writes per file,
reads the file fresh, checks it still matches the content the change was planned against, applies the change
(keeping frontmatter keys and settings keys it doesn't know), writes a temp file and renames it, and reports
`conflict` when the file changed underneath. Creating, moving, renaming and converting items are changes of
the same writer. Each applied change emits `environment_changed` with the affected scope. No other code writes
either kind of data.

- Rejected: handlers writing files directly.
- Rejected: caching parsed files and writing them back (loses concurrent edits and unknown keys).

## Consequences

- Validation, events and history live in one place; the CLI and the window behave the same.
- A hand edit between planning and applying is never overwritten silently.
