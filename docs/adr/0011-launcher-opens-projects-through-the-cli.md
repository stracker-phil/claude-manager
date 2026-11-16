# 0011. Siblings reach Claude Manager only through its CLI; what they read is a contract

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `sibling-apps-talk-through-the-cli`);
reference implementation: Launcher ADRs 0011 and 0047.

## Context

Project Launcher lists the owner's coding projects and will get an action that shows a project's Claude Code
environment in Claude Manager. Claude Manager itself calls no sibling.

## Decision

Siblings reach Claude Manager only through its CLI (`claude-manager open <folder> [--profile <dir>]`, `status
--json`) or its URL scheme, never by reading its config dir. A debug sibling calls the debug binary or a
stand-in, never the release app. The arguments and `--json` fields a sibling uses are pinned by tests in `src-
tauri/src/cli/tests.rs`; a new field is compatible, while renaming, removing or retyping one, or changing an
argument, needs the owner's approval first and names what the sibling must change.

- Rejected: Launcher reading Claude Manager's recents file.
- Rejected: a shared library crate.

## Consequences

- Claude Manager keeps its validation and its one writer.
- The Launcher-side action is built in Launcher, in its own session.
