# 0015. Edits are planned in Rust, reviewed as a diff and applied by id

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `undo`); reference implementation:
DataBee ADR 0007.

## Context

Every write touches a file Claude Code reads into future sessions; a wrong edit costs context or breaks a
skill. The prototype reviewed each save as a full diff before writing and kept a version history.

## Decision

Every write (save a draft, new item or file, duplicate, move, rename, convert to skill, revert) is planned in
Rust (`edits::plan`): the plan holds the changed files with their before- and after-content, the content
hashes it was planned against and the cost change, and is held by id. The page shows the plan as a diff
(inline or side by side) and applies it by id; applying checks the hashes, writes through the one writer (ADR
0007) and stores the before-content in `history/`. Reverting a change plans the inverse and is reviewed like
any other. Plans expire when the window closes.

- Rejected: ops with inverses and a ⌘Z stack (no review step for files Claude reads).
- Rejected: no undo, version history only.
- Rejected: the page writing files (it sends a draft to `edits::plan`, never a write).

## Consequences

- The owner sees every byte before it lands; nothing reaches a file without a reviewed plan.
- History grows with use; pruning by age and count is a Rust rule.
