# 0049. Shared code comes from Burrow by tag, never as a copy

## Status

Accepted (2026-12-03). Inherited from the family catalog (the `burrow` plugin's `app-blueprint` skill;
Burrow's `docs/adopting.md`). Supersedes the "copy it from the sibling" wording of the inherited records: their
Status lines name a sibling record as the reference for the decision, no longer as the source of the code
(ADRs 0005, 0008, 0009, 0013, 0016, 0017, 0023, 0028–0034, [ux.md](../ux.md), [docs/README.md](../README.md)).

## Context

The family's apps each carried their own copy of the same plumbing: the instance lock, the socket, JSON stores,
the command bus and menu bar, the Settings window, menus, sheets, toasts, tooltips, the palette, keys and
motion. Copies drifted, and a fix in one app had to be carried to the others by hand. Burrow now ships that
plumbing as a versioned library.

## Decision

Claude Manager takes its shared code from Burrow v0.5.0, pinned by tag in both places:

- Rust: `burrow-core` (lock, `instance`, `ipc`, `bus`, `json_file`, `json_store`, `lenient`, `fs`, `keys`,
  `keybindings`, `launch`, `no_network`, `error`, `process`, `status`) and `burrow-tauri` (`menu`, `settings_window`, `navigation`, `log`, `dev`)
  in `src-tauri/Cargo.toml`; `test-util` turns on `burrow-core/test-util`.
- TypeScript: `@burrow/ui` in `package.json` (hosts, `Modal`, `ConfirmSheet`, `Toasts`, `TooltipHost`, menus and
  `PopUpButton`, `SegmentedControl`, `Sidebar`, `Splitter`, `Palette`, `SettingsWindow` and its pages and rows,
  the page-command registry and key routing, motion hooks, `ranked`, the query helpers, `useListKeys`, back/forward history, `useLaunchEvents`,
  `createRequestHelpers`) and its stylesheets, imported whole (`@burrow/ui/styles.css`, in the `burrow` cascade
  layer, so the app's own rules win) in `src/styles/index.ts` after the app's palettes; tests use
  `@burrow/ui/testing` (`mockApi`, `createEventHub`). The app's palettes define every token of Burrow's
  contract (`PALETTE_TOKENS`); `src/styles/metrics.css` overrides a few of its metrics.

Where the app needs its own texts or behavior it keeps one thin wrapper; nothing of Burrow is copied into the
repo. What stays the app's own, and why:

- `edits::writer` (`FileWriter` with `Fingerprint` conflicts and `WritePolicy`) and `history/store.rs`: they
  write Claude Code's files and the history folder (ADRs 0007, 0015), which no other app has; Burrow's `fs` and
  `JsonStore` cover app data only.
- Plans, the review sheet and apply by id (`edits::plan`, `src/review/`): Claude Manager's own feature.
- The terminal launcher (`src-tauri/src/terminal/`): only this app launches Claude Code in a terminal.
- `src/components/Modal.tsx`: wraps Burrow's `Modal` with `dismissOnScrim={false}`, so a press beside a sheet
  never loses a draft or a plan; Burrow allows this opt-out.
- Page-command families (`registerFamilies` in `src/commands/registry.ts`, `go.source.<key>`,
  `go.location.<key>`): Burrow's registry knows single ids. `runMenuCommand` runs a menu's `page:` item through
  Burrow's `runPageCommand` without `fromMenuBar`, so a sheet, the palette or a menu holds it back unless the
  command is `aboveOverlays`.
- `in_fresh_environment` (`src-tauri/src/connectors/mod.rs`): Burrow's `process::Run` can't remove inherited
  variables, so `claude mcp list` runs through `/usr/bin/env -u … --`.
- `TokensField` (`src/settings/ClaudeCodePage.tsx`): Burrow's `NumberField` needs `min`/`max` up front, while
  the token limits live in Rust and come back as the save's refusal.
- `EXTRA_NETWORK_CRATES` in `src-tauri/src/lib.rs`: server crates (tiny_http, axum, actix-web, warp) checked on
  top of Burrow's `no_network::NETWORK_CRATES`, which lists clients and plugins only (ADR 0016).
- Smaller gaps keep their own code until Burrow covers them: the terminal picker's segmented control (an option
  can't be disabled), `usePaneLayout` (limits come from Rust), `withKey` (native-menu keys), the toolbar's
  pop-up buttons (icon and caption), the New Item Location `<select>`, and the exported `MenuShortcut` mirror.

- Rejected: copying modules from a sibling app (the earlier practice): copies drift and fixes don't travel.
- Rejected: patching Burrow from here: a module that doesn't fit goes back to Burrow as a change and a new tag.
- Rejected: following Burrow's main branch: an upgrade is a deliberate step with its migration notes.

## Consequences

- A fix in Burrow reaches the app with the next tag; the app's tests reset Burrow's state in `src/test-setup.ts`.
- Upgrading follows Burrow's `docs/adopting.md` → Upgrading: read `CHANGELOG.md` from the old tag to the new
  one, change the tag in `package.json` and `src-tauri/Cargo.toml`, `bun install` and `cargo update -p
  burrow-core -p burrow-tauri`, apply the migration steps, run tests and lint, check the changed components in
  the debug app, and commit as one step ("Update Burrow to X.Y.Z").
- Each own piece above is a candidate to move into Burrow once a second app needs it.
