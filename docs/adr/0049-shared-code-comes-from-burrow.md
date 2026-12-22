# 0049. Shared code comes from Burrow by tag, never as a copy

## Status

Accepted (2026-12-03). Inherited from the family catalog (the `burrow` plugin's `app-blueprint` skill; Burrow's
`docs/adopting.md`).
Updated (2026-12-04): `in_fresh_environment` left the kept-own list, since Burrow's `Run::env_remove` drops the
inherited variables.
Updated (2026-12-04): the terminal picker, `withKey`, the New Item Location `<select>` and `TokensField` left the
kept-own list for Burrow 0.6.0's `SegmentedControl` `disabledOptions`, `setMenuKeys`, `PopUpOption.disabled` and
`NumberField` without limits; the toolbar's pop-up buttons stay (their menus hold actions and key hints).
Updated (2026-12-22): Burrow 0.14.0 took over the command line's launch, the error JSON, dates, the launch events,
the window root with its hosts, the sidebar rows, the search field, the sheets' form and the row commands.

## Context

The family's apps each carried their own copy of the same plumbing: the instance lock, the socket, JSON stores, the
command bus and menu bar, the Settings window, menus, sheets, toasts, tooltips, the palette, keys and motion.
Copies drifted, and a fix in one app had to be carried to the others by hand. Burrow ships that plumbing as a
versioned library.

## Decision

Claude Manager takes its shared code from Burrow v0.14.0, pinned by tag in both places:

- Rust: `burrow-core` (`lock`, `instance`, `ipc`, `remote`, `cli`, `bus`, `json_file`, `json_store`, `lenient`, `fs`,
  `keys`, `keybindings`, `launch`, `no_network`, `error`, `error_json`, `dates`, `process`, `status`, `usage`, `watch`)
  and `burrow-tauri` (`menu`, `settings_window`, `navigation`, `launch`, `folders`, `usage`, `log`, `window`, `dev` with
  `webkit`) in `src-tauri/Cargo.toml`, with the features `ts`, `clap`, `dates`, `watch` and `webkit`; `test-util` turns on `burrow-core/test-util`.
- TypeScript: `@burrow/ui` in `package.json` (`WindowRoot` with its hosts, sheets and their form, toasts, tooltips, menus, controls,
  sidebar rows, `SearchField`, `EmptyState`, `InlineAlert`, `Palette`,
  `SettingsWindow` and its pages, page commands, `itemCommands` and key routing, motion hooks, query and request helpers, list
  keys, history, launch events) and its stylesheets, imported whole in the `burrow` cascade layer from
  `src/styles/index.ts`; tests use `@burrow/ui/testing`. The app's palettes define every token of Burrow's contract
  (`PALETTE_TOKENS`).

Where the app needs its own texts or behavior it keeps one thin wrapper; nothing of Burrow is copied into the repo.
Its own code where Burrow has no fit, each a candidate for Burrow once a second app needs it:

- Claude Code's files: `edits::writer` (`FileWriter`, `WritePolicy`), `history/store.rs`, plans and the review
  sheet (`edits::plan`, `src/review/`), the terminal launcher (`src-tauri/src/terminal/`) (ADRs 0007, 0015).
- Thin wrappers: page-command families and `runMenuCommand`
  (`src/commands/registry.ts`).
- Smaller gaps: `usePaneLayout`, the toolbar's pop-up buttons (`src/shell/Toolbar.tsx`: `PopUpButton` offers only
  choices, while their menus also hold Open Project…, Switch Project…, Manage Profiles… and key hints).

- Rejected: copying modules from a sibling app (the earlier practice); copies drift and fixes don't travel.
- Rejected: patching Burrow from here; a module that doesn't fit goes back to Burrow as a change and a new tag.
- Rejected: following Burrow's main branch; an upgrade is a deliberate step with its migration notes.

## Consequences

- A fix in Burrow reaches the app with the next tag; the app's tests reset Burrow's state in `src/test-setup.ts`.
- Upgrading follows Burrow's `docs/adopting.md` → Upgrading: change the tag in `package.json` and
  `src-tauri/Cargo.toml`, apply the migration steps from Burrow's `CHANGELOG.md`, run tests and lint, check the
  changed components in the debug app, and commit as one step ("Update Burrow to X.Y.Z").
