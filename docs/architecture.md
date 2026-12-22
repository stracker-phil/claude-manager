# Architecture

Claude Manager is a Tauri app that scans a Claude Code environment (profile, project, plugins, managed
settings), resolves which items load and what they cost, and edits Claude Code's files through reviewed plans.
Its moving parts are the scanner and resolver, the cost estimator, the file watcher, the plan-and-apply writer,
the command bus with the CLI, and the React windows (main, Settings).

## Design rules

These rules hold everywhere in the code. Keep them when you change things.

1. **Rust owns the logic; React only renders** ([ADR 0001](adr/0001-rust-owns-the-logic.md)). Validation, ordering,
   filtering, grouping, dates and the CLI are Rust. The page asks, renders and forwards intent.
2. **IPC only in `api.ts` files** ([ADR 0002](adr/0002-ipc-goes-through-the-api-files.md)). Only `src/api/index.ts` (and
   `src/<module>/api.ts`) imports `@tauri-apps/*`. Everything else imports the `api` object, which is also
   what UI tests mock. `src/test/boundary.test.ts` enforces it.
3. **Errors are data** ([ADR 0003](adr/0003-errors-are-kinds-not-messages.md)). Every command returns `Result<T, AppError>`, serialized as
   `{ kind, message, field? }`. The UI branches on `kind` only.
4. **Types are generated** ([ADR 0004](adr/0004-ipc-types-are-generated-from-rust.md)). Every type crossing IPC derives `ts_rs::TS` and
   exports to `src/api/types.gen.ts` (camelCase). Never edit the generated file.
5. **Panics unwind** ([ADR 0005](adr/0005-panics-unwind.md)). A bug fails one command, not the app. Locks are taken with the
   poison-tolerant helpers in `lock` (re-exported from `burrow_core::lock`).
6. **No color literal outside `src/styles/palettes/`** ([ADR 0025](adr/0025-every-color-is-a-palette-token.md)). A Vitest scan enforces it.
7. **The main window follows the approved prototype; Settings stays native** ([ADR 0037](adr/0037-the-main-window-follows-the-prototype.md),
   [ADR 0040](adr/0040-default-appearance-dark-chrome-light-content.md), [ux.md](ux.md)).
8. **One write path into the data** ([ADR 0007](adr/0007-one-write-path-for-app-data-and-claude-code-files.md)). App data changes only through its store's
   `update` (Burrow's `JsonStore`), Claude Code's files only through `edits::writer::FileWriter` applying a reviewed
   plan ([ADR 0015](adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)); each validates, saves and announces the change as an event. No other
   code writes either.
9. **Commands live in Rust** ([ADR 0008](adr/0008-commands-live-in-rust.md)). Menus, shortcuts, the palette and the CLI run
   commands of one bus by id; links only bring the window forward (rule 15).
10. **Small feature modules** ([ADR 0006](adr/0006-small-feature-modules.md)): by feature, pure cores, ports only where a
    swap is real, files under ~400 lines.
11. **Debug is a separate app on demo data** ([ADR 0022](adr/0022-the-debug-build-is-a-separate-app-on-demo-data.md)); nothing in the repo carries
    real data ([`demo-data.md`](../.claude/rules/demo-data.md)).
12. **Local first** ([ADR 0016](adr/0016-claude-manager-has-no-network-code.md)): offline, with no network code at all, and no secrets to keep.
13. **The main thread only dispatches.** Commands that touch files, a subprocess or a menu are `async`
    and block on the blocking pool; menu and window calls run on the main thread and never under a lock.
14. **Logs carry no content:** kinds, ids, counts and lengths only.
15. **Outside input is narrow:** links only bring the window forward, commands take the narrowest argument, and
    files from folders the owner did not write (a cloned project, a plugin) are read with a cap and run nothing
    ([`robustness.md`](../.claude/rules/robustness.md)).

## Process model

- One process holds the window(s); the same binary is the CLI. The first process binds `claude-manager.sock` and
  holds `claude-manager.lock` in the config dir; a second one hands its request over and exits
  ([ADR 0009](adr/0009-the-cli-asks-the-running-app.md)). A launch that cannot take the lock at all fails instead of
  running unlocked beside the owner. The lock, handoff and socket are Burrow's (`burrow_core::instance`,
  `burrow_core::ipc`, limits such as `MAX_CONNECTIONS` in Burrow's `docs/crates.md`): the socket is bound before the
  app is built (`serve_ipc` in `app.rs`, with the app's `ipc::TIMEOUT`); `remote::Remote` answers a malformed line
  with `IpcError::unknown_request()` and logs it by its error class only, a peer's error text sanitized.
- Logging is Burrow's (`burrow_tauri::log`, registered in `app.rs`): `log::start` (in `run`, before the instance lock) keeps
  what is logged early and logs every panic; `log::plugin` makes the log folder 0700 and its `.log` files 0600, opens
  `<product name>.log` with the family's rotation (Burrow's `docs/crates.md`) and applies `--log-level`.
- Startup order (`run` in `lib.rs`, `start` in `app.rs`): parse the command line, take the instance lock or hand
  off, bind the socket, then build the app. `AppState` opens in `burrow_tauri::log::after_logging` (in
  `app.rs`), registered after the log plugin: plugins set up in order during `build`, before the first window
  or command, so a store file Burrow moves aside or repairs at launch logs its warning. A CLI request never
  reaches this point and opens no store.
- Windows are declared `visible: false` and shown by Rust, so `--hidden` never flashes them. Closing hides;
  only Quit ends the app.
- Launch requests wait in Rust until the page listens (`launch_listen`), then reach it as `launch` events with
  the `LaunchEvent` as payload, so does the row `claude-manager item` / `file` selects (`LaunchEvent::Select`). The CLI's subcommands: [cli.md](cli.md).
- `claude-manager://` links arrive through `tauri-plugin-deep-link` and only bring the main window forward
  (`listen_for_links` in `app.rs`, [ADR 0008](adr/0008-commands-live-in-rust.md)); none writes, runs or prefills.
- The file watcher (FSEvents) watches the folders of the open environment, is re-armed on every switch, and
  emits `environment_changed` with what changed (`selection`, `files`, `reload`); scans run on blocking threads
  ([environment.md](environment.md)).
- Background work: the socket server (`burrow_core::ipc::serve`, a tokio task), the watcher's debounce thread,
  the one login-shell lookup of `claude` (`connectors/locate.rs`, its own thread at start), menu commands run by
  `bus::spawn`, and the tasks that follow a switched environment (`menu::follow::follow_environment`,
  `preview::commands::follow_environment`), which drop their result when another environment opened meanwhile.
  `claude mcp list` and every other subprocess run through Burrow's `process::Run` with a timeout
  ([scan.md](scan.md#claude-mcp-list)).

### Timers

Every debounce and delay, in Rust and in the page. Nothing runs on an interval and nothing polls: the file
watcher reports changes, so a hidden window has nothing to stop.

| Timer | Period | Runs while | Does |
|---|---|---|---|
| Watcher debounce (`environment/watcher.rs`) | Burrow's `watch::QUIET`, at most `watch::MAX_WAIT` ([environment.md](environment.md)) | an environment is open and a watched file changed | folds a burst of FSEvents into one `environment_changed` |
| Quit after reply (`remote/mod.rs`) | `QUIT_DELAY` (200 ms) | after `claude-manager quit` | lets the reply reach the CLI before the app exits |
| Search (`list/useCurrentListView.ts`) | `SEARCH_DELAY_MS` ([ux.md](ux.md)) | the owner types in the list's search | asks for the list once typing pauses (Burrow's `useDebounced`) |
| UI state save (`list/useUiStateSync.ts`, `@burrow/ui` `useAutosave`) | `SAVE_DELAY_MS` (300 ms), `SAVE_MAX_WAIT_MS` (2 s) | the main window's selection, mode or filters change | saves `ui.json` once the changes settle, and at least every 2 s while they keep coming |
| Opened item (`navigation/useNavigationSync.ts`) | `OPENED_AFTER_MS` ([navigation.md](navigation.md)) | a row stays selected | tells Rust which item was opened, for Go To |
| Draft check (`editing/ItemEditor.tsx`) | `CHECK_DELAY_MS` ([editing.md](editing.md)) | the editor's draft changes | asks Rust for the draft's issues and cost change |
| Sheet check (`operations/OperationsHost.tsx`) | `CHECK_DELAY_MS` ([file-operations.md](file-operations.md)) | an operation sheet's request changes | asks Rust to check the request; an older answer is dropped |

## Data

- **Input:** Claude Code's own files, read in place: the profile (`~/.claude` or another `CLAUDE_CONFIG_DIR`),
  managed settings, the project's `CLAUDE.md`, `CLAUDE.local.md` and `.claude/`, and plugin folders. In debug
  builds they all point into the demo world.
- **App data:** JSON files in the config dir through Burrow's `JsonStore` (atomic with a random temp name, 0600
  in a 0700 dir, defaults for missing files, unparsable files moved aside by the app's own process only; the CLI
  opens no store, it asks the running app): `settings.json`, `keybindings.json`, `recents.json`, `recent-items.json`,
  `ui.json`, `environment.json`, and `history/` with the before-content of each applied plan
  ([history.md](history.md)).
- **Writes:** `edits::plan` builds a plan held by id; applying it checks the planned-against hashes and writes
  through `edits::writer::FileWriter` (per-file serialization, temp + rename, `conflict` on change, `read_only`
  for managed, plugin and synced files; every change pre-checked before the first write), records it in the
  history (`history::apply_recorded`), then emits `environment_changed` (`applied`). A removed file goes to the
  writer's `TrashBin` ([ADR 0047](adr/0047-removed-items-go-to-the-trash.md)). Details: [data.md](data.md),
  [editing.md](editing.md).
- **Usage log** ([ADR 0051](adr/0051-a-usage-log-records-what-the-owner-does.md)): `<log dir>/usage/usage-YYYY-MM.jsonl` through Burrow's
  `usage` (`src-tauri/src/usage.rs` wraps it; `command_name` names every command by its bus id). Rust records the launch (`app.rs` `launch_how`), quit, windows
  (`window/mod.rs` open and close, `Focused` in `app.rs`, `window/settings.rs`), menu clicks of bus commands
  (`bus::app::spawn`), CLI requests by kind (`remote::handle`) and links. The page records through
  `setUsageRecorder(api.usageRecord)` (both window entries): page commands in `commands/registry.ts`
  (`registerRecorded`, families by prefix), the menus' `page:` items as `menu` (`commands/index.ts`), palette rows
  as `palette` (`CommandPalette.tsx`, `usage/usageId.ts` `usageIdOf` cuts `goto:` and `switch:` to their family),
  buttons as `button`, views (`mainRoute`, `settings/<page>`), overlays, and error kinds (`lib/feedback.ts`).

## Shared code from Burrow

The family's shared code comes from Burrow v0.14.0, pinned by tag: `burrow-core` and `burrow-tauri` in
`src-tauri/Cargo.toml`, `@burrow/ui` in `package.json` ([ADR 0049](adr/0049-shared-code-comes-from-burrow.md)). Nothing
of it is copied into the repo; where the app needs its own texts or behavior it keeps one thin wrapper. What
each module does is in Burrow's `docs/crates.md` and `docs/ui.md`; the map below names where the app uses it.

### Upgrading Burrow

Follow Burrow's `docs/adopting.md` → Upgrading: read its `CHANGELOG.md` from the pinned tag to the new one, change
the tag in `package.json` and `src-tauri/Cargo.toml`, run `bun install` and `cargo update -p burrow-core -p
burrow-tauri`, apply the migration steps, run tests and lint (through the `ci` agent), check the changed
components in the debug app, and commit as one step ("Update Burrow to X.Y.Z"). A module that doesn't fit goes
back to Burrow as a change and a new tag, never as a patch here.

## Repository map

One line per module, added with the code.

**`src-tauri/src/`**
- `lib.rs`: identity consts (`IDENTIFIER`, `APP_NAME`, `LINK_SCHEME`, tested against both Tauri configs),
  `config_dir()`, `run()`; the no-network tests (`burrow_core::no_network`).
- `app.rs`: the Tauri builder, plugins, window events, setup and the run loop.
- `cli/`: argv parsing (`parse` → Burrow's `cli::CliOutcome`, `values.rs`), the reading subcommands' replies (`report.rs`) and
  `reply` with `text.rs` (text for people, `--json` as is) ([cli.md](cli.md)).
- `ipc/`: the app's side of the socket protocol (`IpcMessage`, `IpcError` as Burrow's `remote::IpcError<ErrorKind>`, the timeouts); `instance.rs`: handoff to a
  running app and the instance lock over `burrow_core::instance`, and `ask` over `burrow_core::cli::ask`;
  `remote::Remote` is the `burrow_core::ipc::Handler` that `app.rs` serves.
- `remote/`: handles each `IpcMessage` from another process: `places.rs` moves the window (`open`, `item`, `file`),
  `views.rs` answers the lists, `session` and `environment`.
- `launch.rs`: `LaunchEvent`, held in `burrow_tauri::launch::PageLaunches` until the page calls
  `launch_listen`, and held again while the main window's page loads.
- `bus/`: the app's `Bus` (Burrow's `CommandBus<AppHandle, AppError>`, `app.rs`) and the app's own commands;
  `run_command` for the page ([commands.md](commands.md)).
- `menu/`: the `MENUS` table (`items.rs`), Burrow's menu table from it (`bar.rs`), planning and showing it through
  Burrow's `MenuBar` (`refresh`, `plan_now` in `mod.rs`), Settings → Shortcuts (`shortcuts.rs`), the status bar's key hints (`hints.rs`), the palette's items (`palette.rs`), the Preview menu's sources (`preview.rs`), the lists that follow the environment (`lists.rs`, `follow.rs`: Open Recent, Profile, Go → Source and Location) and `claude-manager commands`' listing (`catalog.rs`).
- `window/`: showing and hiding windows (`burrow_tauri::window::MainWindow`), ⌘W, `page:<id>` commands, the run loop's events (`run_event`: Burrow's, the Dock click in the usage log, no subprocess left at quit); `settings.rs` the Settings window (`burrow_tauri::settings_window::SettingsWindow`). The
  navigation guard that keeps webviews on app pages is `burrow_tauri::navigation::guard()`, registered in `app.rs`.
- `status.rs`: Settings → Status (`app_status`, with the settings files reset at launch); `folders.rs`: Open Log Folder, Show Data Folder and Show Usage Log, on `burrow_tauri::folders`.
- `commands.rs` + `handlers.rs`: core Tauri commands and the list of every command.
- `store/`: private dirs, `JsonStore` and `lenient` re-exported from Burrow (`burrow_core`); `store/settings/` the settings
  (`settings.json`, `keybindings.json` on Burrow's `KeybindingsStore`) and their Tauri commands, which announce `settings_changed`;
  `recents.rs`, `recent_items.rs`, `ui.rs` with the pane widths in `panes.rs`, `open_environment.rs` ([data.md](data.md)).
- `claude_paths/`: every Claude Code location (profiles, managed settings, project files, memory, plugins,
  synced items, item folders); the demo world in debug builds.
- `scan/`: the item model and type table, frontmatter with the bundled schema, imports, one scanner per source
  in `scan/sources/` ([scan.md](scan.md)).
- `environment/`: resolving a scan (`rules.rs`: settings precedence, MCP approval, output style, shadowing;
  `switched_off.rs`: plugins that are off, connectors off for the project or not connected),
  `EnvItem`, profile discovery, the selection, the open environment with its cached scan (`session.rs`), the
  file watcher, the lifecycle of the open environment (`lifecycle.rs`) and the commands
  ([environment.md](environment.md)).
- `list/`: the main window's sidebar groups and list sections for a `ListQuery` (mode, sidebar group, search,
  every-session filter, sort by cost): grouping, a group's summary (`group_scope.rs`, a plugin's facts in
  `scope.rs`), each group's items and cost (`tally.rs`), the row figures
  (`figures.rs`), the context tree (imports below CLAUDE.md files, rules and memory
  notes), Files mode's locations and folder trees (`files.rs`), counts that follow the filters, the status bar's
  summary of the selection (`summary.rs`, `selection_summary`), the header (`header.rs`), the rows' second lines
  (`lines.rs`) and file roles (`roles.rs`); `list_view`, `get_ui_state`, `save_ui_state`, `pane_layout`,
  `set_pane_widths` ([environment.md](environment.md#the-list-src-taurisrclist)).
- `detail/`: the detail pane's content for a list row (`for_row`): title, lead, property table, the Markdown body
  as a block tree (`markdown.rs`, `blocks.rs`), readable settings with what each known key does (`setting_keys.rs`), MCP servers and hooks with secrets masked, imports,
  the raw source, a file's text; `item_detail`, `reveal_in_finder` ([reading.md](reading.md)).
- `overview/`: the environment overview for the Environment entry and the sidebar's donut: insights ("Worth a
  look", `insights.rs`, `imports.rs`), the By source and By type tables (`tables.rs`), the breakdown by category
  and item, the donut's arcs and the context panel (`panel.rs`); `get_overview`
  ([overview.md](overview.md)).
- `preview/`: the session preview: the blocks a new session starts with (`blocks.rs`), their text in segments
  as Claude Code loads them with imports in place (`text.rs`), the layers that resolve the scan again without a
  source or with a plugin that is turned off, the switches shared by the view, the menu and the palette
  (`switches.rs`, `PreviewState` in `AppState`), `session_preview`, `preview_switches` and the bus commands
  `preview:include:<key>`, `preview:reset` (`commands.rs`) ([overview.md](overview.md)).
- `sessions/`: Claude Code's session logs, read-only ([data.md](data.md#session-logs-sessions)): `log.rs` (a log's
  summary), `LogCache` and `observe` (`mod.rs`, what the environment measures with), `transcript.rs` (a log read in
  full: the conversation and the measured start by category), `turns.rs` (the conversation as turns with an
  activity line each), `view.rs` (the Sessions list and a past session's detail with its donut and panel),
  `export/` (a range of turns shared as Markdown, HTML, SVG or PNG, redacted; [ADR 0044](adr/0044-session-exports-are-written-where-the-owner-chooses.md)) and `commands.rs`
  (`session_list_view`, `session_detail_view`, `session_export_preview`, `save_session_export`,
  `resume_session`).
- `navigation/`: Go To's items with the recently opened first (`go_to.rs`), the glossary (`glossary.rs`) and what the
  CLI names (`lookup.rs`: an item by type and name, a file's row, a filter's list query, `RowTarget`);
  `go_to_items`, `note_item_opened`, `glossary` ([navigation.md](navigation.md)).
- `cost/`: the token estimate per content kind, each item's every-session / when-used cost, the totals by
  category with the core share and the context-window shares, measured against the `Budget` from Settings
  (`budget.rs`).
- `edits/writer/`: `FileWriter`, the one write path into Claude Code's files, with `Fingerprint` conflicts,
  `WritePolicy` for read-only places and `TrashBin` for removed files (`trash.rs`).
- `edits/ops/`: New Item (templates per type), New File, Duplicate, Move, Rename, Convert to Skill and Remove as plans;
  the places items may go (`places.rs`), the item an operation starts from (`source.rs`), names (`names.rs`), the
  Tauri commands ([file-operations.md](file-operations.md)).
- `edits/`: what a row edits (`target.rs`), drafts and composing a file's new text with the frontmatter changed in
  place (`draft/`), plans with their diff and cost change held by id (`plan/`), the editor's core (`editor.rs`) and
  its commands; `Editing` (held plans, unsaved changes) in `AppState` ([editing.md](editing.md)).
- `history/`: what each applied plan replaced (`snapshot.rs`, `entry.rs`), kept and pruned in the data folder
  (`store.rs`), a file's history and Show Changes (`view.rs`), Revert as a plan (`revert.rs`), the Tauri commands
  ([history.md](history.md)).
- `connectors/`: `McpList` and `ClaudeCli` (`claude mcp list`, with a timeout, as in a fresh terminal),
  `listing.rs` parses its output, `locate.rs` finds `claude` through a login shell once, Burrow's `process::Run` runs both in a process group with a timeout and an output cap.
- `terminal/`: `TerminalLauncher`, `SystemTerminal` and its `.command` script (`script.rs`, `system.rs`), the terminal
  apps (`apps.rs`), `claude:launch` ([launch.md](launch.md)).
- `time_format.rs`: dates and times in the Mac's region format (Burrow's `dates::DateLocale`), one fixed form in tests
  ([ADR 0010](adr/0010-rust-formats-time-and-dates.md)).
- `usage.rs`: the usage log on Burrow's `usage` (`manage`, `record_command`, `record_cli`, `record_window`, the
  `usage_record` command; [ADR 0051](adr/0051-a-usage-log-records-what-the-owner-does.md)).
- `state.rs`: `AppState` and `Sources` (real or faked outside sources, picked in `lib.rs` `sources`).
- `error.rs` (`From<SaveError>` maps a failed store save), `events.rs`; `lock` is `burrow_core::lock`.
- `dev.rs` (debug only): `burrow_tauri::dev` under the `CLAUDE_MANAGER` prefix (window frame, background launch,
  `eval`), the `CLAUDE_MANAGER_REAL_*` switches, the stand-in MCP delay, `dev seed`;
  `dev/snapshot.rs`: `dev snapshot`, the in-app window capture on `burrow_tauri::dev::webkit` (ADR 0041).
- `test_support/`: fixtures for unit and integration tests, `demo/` (the demo world), `fakes/` (stand-in
  `claude mcp list`, recording terminal launcher), `large.rs` (a generated large environment).

**`src/`**
- `api/index.ts`: the `api` object, `toAppError` (Burrow's `createErrorReader`), event payloads; `api/types.gen.ts` is generated.
- `App.tsx` (the main window's frame, palette and overlays in Burrow's `WindowRoot`, which brings the hosts, the error
  boundary and the dimming of an inactive window), `main.tsx`; `shell/Shell.tsx` (the frame, on Burrow's `Sidebar` and `Splitter`),
  `shell/Toolbar.tsx` (Burrow's `HistoryButtons` beside the traffic lights, the project as the title with its path, Launch
  Claude Code, the profile pop-up; its pop-up buttons call Burrow's `openMenu`),
  `shell/useClaudeLaunched.ts` (the launch's toast),
  `shell/StatusBar.tsx` (the selection's summary and the key hints), `shell/EnvironmentTotal.tsx` (the status
  bar's every-session total with its share of the context, or the session preview's change).
- `sidebar/Sidebar.tsx` (Burrow's `SidebarRow` and `SidebarSection`): Environment, Sessions, the Sources / Types / Files switch, All Items and the mode's
  groups; `sidebar/CostSummary.tsx` (`Donut.tsx`, `WindowBars.tsx`): the context panel with the donut, its legend,
  the window bars, the model line and the category highlight.
- `overview/`: the Environment entry's detail (`OverviewView.tsx`, `InsightList.tsx`, `CostTable.tsx`, `Breakdown.tsx`,
  `WindowShares.tsx`) and `links.tsx` (rows that select their list row); `preview/`: Sessions → Preview's
  detail (`SessionPreviewView.tsx`), a block's text (`BlockText.tsx`) and its folded blocks (`state.ts`) ([overview.md](overview.md));
  `sessions/`: the Sessions page: `SessionList.tsx` (the list pane's strip and list, Preview first), `SessionView.tsx`
  (a past session's detail), `ExportSheet.tsx` (a range of turns exported, with its preview) and `state.ts` (`useSessions`: the selected session, `null` for Preview); the context
  panel shows the selected session's donut and panel (`queries/useSessions.ts`).
- `list/`: the list pane: `state.ts` (the `useList` store: mode, sidebar selection, selected row, filter, sort,
  search, folded folders), `useUiStateSync.ts` (restores and saves `ui.json`), `rows.ts` (pure: folding, the
  rows ↑↓ move through, the selection after a mode switch, the query), `ItemList.tsx`, `ListRowView.tsx` (two-line
  rows), `ListStrip.tsx` (the header: title, subtitle, New, Burrow's `SearchField`, the toggles), `LoadDot.tsx` (Files mode's dots and
  legend), Burrow's `useListKeys` (↑↓, type-to-select, ↵ edits), `useCurrentListView.ts` (the search waits `SEARCH_DELAY_MS` for the next
  keystroke, Burrow's `useDebounced`); a row's right-click opens its reading actions. `shell/Shell.tsx` draws the
  sidebar's and the list's drag handles with Burrow's `Splitter`; `shell/usePaneLayout.ts` keeps their widths in
  `ui.json` (limits from Rust).
- `editing/`: the item editor ([editing.md](editing.md)): `state.ts` (`useEditor`), `actions.ts` (Edit, Cancel,
  Save, Apply, the unsaved-changes questions), `useEditorSync.ts`, `ItemEditor.tsx`, `EditableProperties.tsx`,
  `controls.tsx`, `TokenField.tsx`, `ReviewHost.tsx` (the editor's review).
- `review/`: the review sheet the editor, the operations and Revert share: `ReviewSheet.tsx` (with `LayoutSwitch`,
  `FilePath`), `DiffView.tsx`.
- `history/`: a file's history ([history.md](history.md)): `state.ts` (`useHistory`), `actions.ts` (open, Show
  Changes, Revert, Apply), `HistorySheet.tsx`, `ChangesSheet.tsx`, `HistoryHost.tsx` (the sheet, Show Changes or the
  revert's review; `history_failed` toasts).
- `operations/`: the operation sheets ([file-operations.md](file-operations.md)): `state.ts` (`useOperations`),
  `actions.ts` (open, check, review, apply, select the result or Show), `NewItemSheet.tsx`, `NewFileSheet.tsx`,
  `TransferSheet.tsx`, `SheetParts.tsx` (on Burrow's `SheetForm` and `FormField`), `OperationsHost.tsx` (the sheet or its review), `offers.ts` (which
  operations Rust offers on a row), `rows.ts` (the row menu's entries), `removal.ts` + `RemovalHost.tsx` (Remove…
  and its review).
- `issues/`: the shown item's issues for Next Issue (`state.ts`, `useIssues`), published by the shown view and
  revealed at their field (`reveal.ts`, `places.ts`).
- `detail/`: the detail pane ([reading.md](reading.md)): `DetailPane.tsx` (the shown row's detail or the empty
  state), `DetailStrip.tsx` (Edit, Outline, Show Source, Show History, Reveal in Finder), `ItemDetailView.tsx`, `DetailHeader.tsx`,
  `PropertyTable.tsx`, `ScopeView.tsx` (a sidebar group's summary), `ImportList.tsx`, `MarkdownView.tsx` + `Inlines.tsx` (the block tree), `folding.ts`,
  `state.ts` (`useDetail`: folds, Show Source), `actions.ts` (reading actions, a row's menu), `useShownRow.ts`.
- `commands/`: each window's page commands, registered in Burrow's page-command registry with its key routing
  (`installPageKeys`, `registerPageCommands` in `index.ts`); `registry.ts` adds the command families
  (`registerFamilies`) and `runMenuCommand` (a menu's `page:` item, held back while a sheet, the palette or a menu
  is open); `useShortcutOverrides.ts` hands the owner's keys to Burrow (`setBindingOverrides`), `useMenuKeys.ts` the native
  menu's (`setMenuKeys`, for `data-command` tooltips and `useBindingLabel`).
- `usage/`: `usageId.ts`, what the usage log records of a palette row's id (`usageIdOf`) and the main window's page
  kind (`mainRoute`)
- `palette/`: the ⌘K palette (`CommandPalette.tsx` on Burrow's `Palette`), its rows from the menus and Settings pages (`commands.ts`),
  Go To's items and the projects (`goTo.ts`), the sections per prefix (`sections.ts`), prefixes.
- `navigation/`: the back and forward history (Burrow's `visit`/`stepBack`/`stepForward` with the app's `Place`, rules
  and `useHistory` store), moving through it and Go To (`travel.ts`), recording moves and opened items (`useNavigationSync.ts`), glossary keys (`glossary.ts`)
  ([navigation.md](navigation.md)).
- `registry/settingsPages.ts`: Settings pages by id (Burrow's `SettingsPage` with a group and an order).
- `settings/`: the pages (Claude Code, Profiles, Appearance, Shortcuts, Status, Privacy & Data, About;
  `pages.tsx` registers them), mostly on Burrow's page parts (`AboutPage`, `AppearanceRow`, `ShortcutsPage`,
  `DataFolderRow`, `DiagnosticsGroups`, `NumberField`); `shortcuts/` (the rows from the menu and the page commands), `privacy/` (Privacy &
  Data with Clear History).
- `windows/settings/`: the Settings window's entry (`index.html`, `SettingsApp.tsx` on Burrow's `WindowRoot`,
  `SettingsWindow` and `useSettingsRoute`).
- `queries/`: TanStack Query reads (`useEnvironment`, `useProfiles`, `useRecentProjects`, `useGoToItems`,
  `useGlossary`, `useListView`, `useSelectionSummary`, `useStatusHints`,
  `useItemDetail`, `useOverview`, `useSessionPreview`, `useFileHistory`, `useHistoryInfo`, settings, menus) and
  `useEvents` (which event makes which read stale); `queryClient.ts` shows a failed read as an error toast unless
  its query is `QUIET` (the item detail, Status, Shortcuts, Profiles and a file's history show the failure themselves).
- `components/`: `Switch.tsx` (on Burrow's `SwitchInput`). Sheets (`Modal`), the in-page menu (`openMenu`,
  `openContextMenu`, `PopUpButton`), `toast` and `SegmentedControl` come from `@burrow/ui`.
- `lib/`: `icons.tsx` (the lucide icon for each `Icon` Rust names, item types tinted with `--type-*`), `categories.tsx`
  (each cost category's `--chart-*` token), `theme.ts` (the content's and the chrome's scheme from the appearance, over Burrow's `applyAppearance`; the remembered look paints first), `focus.ts`,
  `useApiEvent.ts` (a Rust event heard while a component is mounted, over Burrow's `useListen`),
  `feedback.ts` (Burrow's `createErrorReporting`: a toast "<failure>: <reason>", in the log only the failure and the
  error's kind). Glides and presence, ranking (`ranked`) and the launch events (`useLaunchEvents`, mounted in `App.tsx`) are Burrow's.
- `state/store.ts` (UI-only zustand state: sidebar, palette).
- `styles/`: `palettes/` (every color: `light.css`, `dark.css`, and `chrome.css` over dark for the Default chrome;
  every token of Burrow's `PALETTE_TOKENS`), `accent.css`, `metrics.css` (the app's overrides of Burrow's metrics),
  `shell.css`, `sidebar.css`, `list.css`, `detail.css`, `codemirror.css`, `editing.css`,
  `operations.css`, `overview.css`, `sessions.css`, `overlays.css`, `icons.css`, `settings.css`; `index.ts` is the
  cascade, with Burrow's stylesheets (`@burrow/ui/styles/*`, its components' CSS) after the palettes and before the
  app's own.
- `test/`: `apiMock.ts` (Burrow's `mockApi` and `createEventHub`) and the boundary test; `src/test-setup.ts` installs Burrow's DOM stubs and
  resets its window state after each test.

## Webview hardening

- CSP in `src-tauri/tauri.conf.json` (`csp` and `devCsp`): `script-src 'self'`, `style-src-elem 'self'`, no
  frames, objects, base URI or form actions, `connect-src` only to IPC ([ADR 0017](adr/0017-hardened-runtime-strict-csp-and-no-navigation.md)).
  `style-src-elem` is in `csp` only; the debug build runs `csp` too (`devCsp` is for `tauri dev`). It blocks the
  `<style>` element CodeMirror's style-mod adds to the document (constructed sheets only for shadow roots), so
  the source editor's base rules ship as `src/styles/codemirror.css`; the blocked element leaves one CSP report
  in the console.
- `burrow_tauri::navigation::guard()` keeps every webview on the app's own pages; web links go through `open_url`,
  which opens https links with a host and without credentials only (`commands::is_web_url`).
- The bundle is signed with the hardened runtime (`scripts/sign-app.sh`).

## Platform

macOS on Apple Silicon only; see [adapting.md](adapting.md) for every macOS- or name-specific place.
