# 0051. A usage log records what the owner does, by id and kind only

## Status

Accepted (2026-12-15). Inherited from the family catalog (app-blueprint: `usage-log`).

## Context

The owner wants to see which commands, pages and windows they use, to decide what to improve or drop. Burrow
0.12.0 ships the log (`burrow_core::usage`, `burrow_tauri::usage`, the page's recorder in `@burrow/ui`). Claude
Manager's command ids can carry a path: the palette's `switch:<project folder>` and `goto:<item>`, the Go menu's
`page:go.location.<folder>`, Rust's `project:select:<folder>`.

## Decision

Claude Manager records on Burrow's usage log in `<log dir>/usage/usage-YYYY-MM.jsonl`, on by default, switched in
Settings → Privacy & Data → Usage ("Record usage", `recordUsage` in `settings.json`, `set_record_usage`), with
"Show Usage Log" (`app:usageLog`). Month files older than 12 months are deleted at launch. `src-tauri/src/usage.rs`
wraps Burrow's module; `docs/architecture.md` → Data names every place that records.

- Ids are recorded without arguments: Rust's families through Burrow's `usage_id` (cut after the second colon),
  the bus's `page:` items by the page, which records a page family by its prefix (`go.location`) and the palette's
  `goto:` and `switch:` rows by their family (`usage/usageId.ts` `usageIdOf`).
- CLI requests are recorded by their kind (`cli:open`), links as `app:show`.
- Rejected: off by default (the log stays on this Mac and holds no content; the owner asked for the data).
- Rejected: recording page buttons that call `api.runCommand` (few, and their id is the bus command's anyway).

## Consequences

A new page command needs no code to be recorded; a new command family whose argument names a place must be cut
in `usageIdOf` or by a family prefix. Burrow change request: `usage_id` keeps `/`, so a one-colon family keeps its
argument (`review.md`).
