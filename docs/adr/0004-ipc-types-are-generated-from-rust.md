# 0004. IPC types are generated from Rust

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `generated-ipc-types`).

## Context

The prototype mirrored `main/services/types.ts` by hand in `renderer/lib/types.ts`; the two drifted more than once.

## Decision

Every IPC type derives `ts_rs::TS` and exports camelCase to `src/api/types.gen.ts` (one file per module). `bun run
types` regenerates; `bun run lint` fails when the result differs from the committed file. `.cargo/config.toml` sets
`TS_RS_EXPORT_DIR` and `TS_RS_LARGE_INT = "number"`. Constants the page mirrors by hand get a Rust test that
compares them. A Burrow type that crosses IPC as it is (`burrow_tauri::menu::MenuShortcut`) takes its TS type from
`@burrow/ui`, which ships the same shape, through `src/api/index.ts`.

- Rejected: hand-written TS types.
- Rejected: specta/tauri-specta.
- Rejected: JSON Schema.

## Consequences

- A renamed field fails the build instead of a user.
- Tests and lint never run at the same time; both regenerate the file.
