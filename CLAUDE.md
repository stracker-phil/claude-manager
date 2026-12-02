# Claude Manager

Claude Manager shows what Claude Code loads into a session and what it costs, and lets the owner change it
safely. It resolves an environment (a profile such as `~/.claude`, optionally a project, the enabled plugins
and managed settings), lists every item it brings (CLAUDE.md files, rules, skills, agents, hooks, MCP servers,
output styles, settings) by source, type or file, estimates each item's every-session and when-used cost,
previews the session's context, and edits items through reviewed plans. It does not run Claude, call any API or
sync anything. The step plan lives in `docs/plan/` (gitignored); build only what the current step asks for.

Claude Manager is part of the owner's family of macOS apps and inherits its architecture, process and look from the
family catalog (the `burrow` plugin's `app-blueprint` skill, `../burrow`). Shared code comes from Burrow by tag,
never as a copy. The sibling apps (leave out this app's own entry):

- **Taskboard** (`../taskboard`): the newest decisions, scripts and process
- **Daybook** (`../daybook`): the command bus, extra windows, the menu bar
- **TimeTracker** (`../timetracker`): SQLite with sqlx, undo, seeds, MCP
- **DataBee** (`../databee`): plugins and ports, plan-review-apply writes
- **Launcher** (`../project-launcher`): Settings search and Shortcuts; it opens projects here through the CLI

Read them and Burrow; never write to them. Claude Manager differs only where its job differs; each deviation has an ADR.

## Rules

- Every step ends in a commit, so it can be reverted. Commit each finished part of a step as soon as it is
  green, not only at the end.
- Never push. Only commit locally.
- Write unit tests for every change and run them (through the `ci` agent) before every commit; tests and
  lint must be green.
- Tests pin behavior, not internals: public interfaces only, no log assertions, no call counts.
- Refactor continuously: when a file grows large (over ~400 lines of production code) or complex, simplify it
  and split it into focused modules in the same step, without asking.
- Keep modules small, isolated and replaceable ([ADR 0006](docs/adr/0006-small-feature-modules.md)): by feature, pure cores, a
  trait only where a second implementation exists today. No speculative abstractions.
- Demo data only: code, docs, tests, commits and screenshots never contain the owner's real data
  (`.claude/rules/demo-data.md`). The debug build runs on its own data folder with the demo seed.
- UI changes follow `docs/ux.md` and `.claude/rules/stable-controls.md`.
- New code follows `.claude/rules/robustness.md` (threads, files, outside content, the page).
- The implementation plan lives in `docs/plan/` (gitignored) and holds only what is still to do; its layout
  and cleanup are in `.claude/rules/plan.md`. Each step stands on its own, so any session can pick it up,
  and a session may work through several steps in a row.
- Changes to the family catalog go through the owner (`burrow:app-blueprint`, mode `record`); never edit it from here.

## Docs
Technical docs live in `docs/` (index: `docs/README.md`). Read `docs/architecture.md` and the page of the
layer you change before changing it; `docs/ux.md` is the design language; `docs/adapting.md` lists everything
macOS- or name-specific. Decisions are in `docs/adr/`, one record per decision, updated when it changes.
Update the affected docs page in the same commit when behavior, commands, files or extension points change.
Document by file and symbol, never by line number.

## Stack
- Rust backend in `src-tauri/` (rustup stable, edition 2024; Homebrew rustup is keg-only:
  `/opt/homebrew/opt/rustup/bin`)
- Tauri 2 + React 19 + TypeScript in `src/`, bun as package manager, zustand, lucide-react, Vitest
- macOS, Apple Silicon only

## Architecture
- Rust owns all logic; React only renders ([ADR 0001](docs/adr/0001-rust-owns-the-logic.md)). Only `api.ts` files call
  `invoke`/`listen` ([ADR 0002](docs/adr/0002-ipc-goes-through-the-api-files.md)).
- Errors cross the boundary as `{ kind, message }` ([ADR 0003](docs/adr/0003-errors-are-kinds-not-messages.md)). IPC types are generated with
  ts-rs ([ADR 0004](docs/adr/0004-ipc-types-are-generated-from-rust.md)).
- Commands live in a Rust bus; menus, shortcuts, palette, CLI and links run them by id
  ([ADR 0008](docs/adr/0008-commands-live-in-rust.md)).
- The CLI is the same binary and asks the running app over a Unix socket ([ADR 0009](docs/adr/0009-the-cli-asks-the-running-app.md)).
- No color literal outside `src/styles/palettes/` ([ADR 0025](docs/adr/0025-every-color-is-a-palette-token.md)); the main window follows
  the prototype mockup, Settings and overlays the family look ([ADR 0037](docs/adr/0037-the-main-window-follows-the-prototype.md), `docs/ux.md`).
- Debug builds: `Claude Manager (Debug)`, `com.philippstracker.claude-manager.debug`, own data and socket, demo seed, dev
  hooks; never installed ([ADR 0022](docs/adr/0022-the-debug-build-is-a-separate-app-on-demo-data.md)).
- App data is JSON files only ([ADR 0012](docs/adr/0012-json-files-only-no-database.md)); Claude Code's files are read in place and written
  only through `edits::writer` ([ADR 0007](docs/adr/0007-one-write-path-for-app-data-and-claude-code-files.md)).
- Every write is planned in Rust, reviewed as a diff and applied by id ([ADR 0015](docs/adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)).
- Page reads go through TanStack Query; the file watcher's events invalidate them ([ADR 0014](docs/adr/0014-page-reads-go-through-tanstack-query.md)).
- Appearance Default (dark chrome, light content) / Automatic / Light / Dark ([ADR 0039](docs/adr/0039-default-appearance-dark-chrome-light-content.md)).
- No network code at all; costs are local estimates ([ADR 0016](docs/adr/0016-claude-manager-has-no-network-code.md)).
- A Dock app that keeps running when its window closes ([ADR 0035](docs/adr/0035-a-dock-app-that-keeps-running.md)), with a status bar
  for the selection, the total and key hints ([ADR 0038](docs/adr/0038-the-status-bar-shows-the-selection-and-key-hints.md)).
- Repository map: `docs/architecture.md`.

## Commands
Test, lint and format-check commands run through the `ci` agent, never in the main context.
- `bun run test`: Vitest and Rust unit tests
- `bun run lint`: IPC types drift check, tsc, ESLint and clippy on production code (warnings are errors)
- `bun run release major|minor|patch`: bumps the version, builds the signed release `.app`, installs
  it (`scripts/install.sh`), commits "Release X.Y.Z", tags it and cleans the build folder (`scripts/release.sh`,
  `scripts/clean-build.sh`, [ADR 0020](docs/adr/0020-every-release-build-gets-a-new-version.md)); major only with the owner's approval
- `bun run build:app` + `scripts/dev/launch.sh`: debug build, restarted next to the terminal without stealing focus
- `scripts/stop-app.sh <debug CLI path>`: whoever launches the debug app for a check quits it when done
- `scripts/dev/js.sh` / `scripts/dev/screenshot.sh`: drive (store: `window.claudeManager`) and capture the running
  debug window in the background; `scripts/dev/e2e.sh` checks that nothing jumps
- Signing prefers an Apple Development certificate (Xcode, free Apple ID; [ADR 0019](docs/adr/0019-builds-are-signed-with-an-apple-development-certificate.md)); without one,
  `scripts/create-signing-cert.sh` (once per Mac) makes the local fallback that keeps privacy grants

## Workflow
Finish every step with the `ship-step` skill. Rules in `.claude/rules/`; `testing.md` says which agents in
`.claude/agents/` write and run tests.
