# 0044. Session exports are written where the owner chooses

## Status

Accepted (2026-11-19).

## Context

The owner shares past sessions to show how they work. A session log holds far more than a reader wants (every
tool call, what came back) and private details (the home folder's path, addresses, keys pasted into a prompt or
printed by a command). The app had written only its own data and Claude Code's files, both through
`edits::writer` ([ADR 0007](0007-one-write-path-for-app-data-and-claude-code-files.md)), whose changes are text and
whose plans are reviewed as diffs ([ADR 0015](0015-edits-are-planned-reviewed-and-applied-by-id.md)).

## Decision

Exporting a past session writes a new file the owner picks in the macOS save panel (`sessions/export/`,
`save_session_export`). The export is a range of turns at a detail level (Story, Steps, Full), with private
details left out by default (the home folder as `~`, email addresses and token-like strings masked, tool results
left out), in one of four formats: Markdown, a self-contained HTML page (inline CSS, no scripts), and a console
card as SVG or as PNG (drawn in Rust with `resvg` and the Mac's own fonts, offline). The sheet previews exactly
what is saved: the Markdown as text, the other formats as the card. The file is written whole beside the target and
moved over it (`burrow_core::fs::write_atomic_keeping_mode`: a replaced file keeps its permission bits, a new one
gets 0644); the writer's policy still refuses a place inside a protected folder. It is not a plan and has no
review, undo or history: the save panel is the confirmation, and it asks before replacing a file.

- Rejected: exports through `FileChange`; a PNG is not text, and a diff of a new file the owner just chose
  reviews nothing.
- Rejected: drawing the PNG from the HTML page in a hidden web view; it needs the main thread and a window, and the
  card is simpler as fixed-width lines.
- Rejected: redaction off by default; one shared file with a key in it is one too many.

## Consequences

- Exports are the owner's files: the app never reads, watches or changes them again.
- The HTML page and the card carry their own colors (`export/html.rs`, `export/card.rs`): they are seen outside the
  app, where its palette tokens ([ADR 0025](0025-every-color-is-a-palette-token.md)) don't exist.
- An image refuses a range of more than 160 lines; Markdown and HTML take any range.
- The masks are heuristics: the preview is where the owner checks what leaves the Mac.
