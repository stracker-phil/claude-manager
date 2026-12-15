# Adapting Claude Manager

Everything that is specific to the name, to macOS or to the owner's setup, for renaming, porting or forking.
`CLAUDE.md` points to `.claude/rules/`; the `ship-step` skill runs after every step; `.claude/agents/` hold
the subagents for tests, suites and reviews. Every new name-, path- or platform-specific place gets a row here.

## Family catalog

Last aligned with the catalog: 2026-12-15. The next adoption or upgrade checks each entry of the catalog's
`references/log.md` after this date and moves the date forward when its plan is done.

## Identity

| What | Release | Debug | Where |
|---|---|---|---|
| Product name | `Claude Manager` | `Claude Manager (Debug)` | `tauri.conf.json` `productName` and window title, `tauri.debug.conf.json`, `lib.rs` `APP_NAME`, `index.html` |
| Bundle identifier | `com.philippstracker.claude-manager` | `com.philippstracker.claude-manager.debug` | both configs and `lib.rs` `IDENTIFIER` (tested); names the config dir and logs (`scripts/dev/js.sh`, `scripts/dev/screens.sh`) |
| Binary and CLI | `claude-manager` | the same, called by path | Cargo package name (also the self dev-dependency), `cli/` |
| Installed links | `~/Applications/Claude Manager.app`, `~/.local/bin/claude-manager` | never installed | `scripts/install.sh` |
| URL scheme | `claude-manager://` | `claude-manager-debug://` | both configs and `lib.rs` `LINK_SCHEME` (tested) |
| Socket and lock | `claude-manager.sock`, `claude-manager.lock` in the config dir | its own | `lib.rs`, `instance.rs` (`LOCK_NAME`), `scripts/dev/js.sh` |
| Config dir | `~/Library/Application Support/<identifier>/` | its own | `lib.rs` `config_dir()` |
| Logs | `~/Library/Logs/<identifier>/<product name>.log` | its own | Tauri `app_log_dir`, `burrow_tauri::log` |
| Signing | `CLAUDE_MANAGER_SIGN_IDENTITY`, else Apple Development, else `Claude Manager Local Signing` | same | `scripts/sign-app.sh` |
| Env vars | `CLAUDE_MANAGER_SIGN_IDENTITY` | adds `CLAUDE_MANAGER_WINDOW_FRAME`, `CLAUDE_MANAGER_BACKGROUND`, `CLAUDE_MANAGER_ALLOW_FOCUS`, `CLAUDE_MANAGER_DEV_TERMINAL`, `CLAUDE_MANAGER_REAL_CLAUDE`, `CLAUDE_MANAGER_REAL_LAUNCH`, `CLAUDE_MANAGER_STAND_IN_MCP_DELAY_MS` | `dev.rs` (`PREFIX`, passed to `burrow_tauri::dev`), `scripts/dev/` |
| Dev store | none | `window.claudeManager`, and `window.claudeManagerOverlays` (the open question, prompt or menu) (`VITE_DEV_HOOKS=1`) | `src/main.tsx`, `src/windows/settings/main.tsx` |
| Signature hue | `--app-hue` pink (`#FF2D55`, Dark `#FF375F`) | the same | `src/styles/palettes/light.css`, `dark.css` ([ADR 0050](adr/0050-a-pink-signature-hue-tints-the-sidebar.md)) |
| Usage log | `usage/` in the log folder, lines with `"app": "claude-manager"` | its own log folder | `src-tauri/src/usage.rs` `SOURCE` ([ADR 0051](adr/0051-a-usage-log-records-what-the-owner-does.md)) |
| Data | the owner's | the demo seed | `src-tauri/src/test_support/` |
| Claude Code roots | `~/.claude`, `~/.claude.json`, `/Library/Application Support/ClaudeCode/` | `<config dir>/demo-world/home/` (shown as `~`) | `src-tauri/src/claude_paths/` |
| `claude` binary | `~/.local/bin`, `~/.claude/local`, `/opt/homebrew/bin`, `/usr/local/bin`, else a zsh login shell's `command -v claude` | the stand-in | `src-tauri/src/connectors/` |
| Recorded launches | none | `launches.jsonl` in the config dir | `src-tauri/src/test_support/fakes/` |
| Removed items | the Mac's Trash | `Trash/` in the config dir | `state.rs` `trash_bin`, `edits/writer/trash.rs` ([ADR 0047](adr/0047-removed-items-go-to-the-trash.md)) |
| Author, license | Philipp Stracker <info@philippstracker.com>, MIT | | `Cargo.toml`, `LICENSE` |

## Network hosts

None: the app has no network code; unit tests check `Cargo.toml` and the dependency tree
([ADR 0016](adr/0016-claude-manager-has-no-network-code.md)). A new host or listener needs an ADR and a row here.

## Platform-specific code

- macOS on Apple Silicon only: the config path, Unix sockets, the overlay title bar, the Dock model,
  codesigning (`scripts/sign-app.sh`, `scripts/create-signing-cert.sh`).
- Dev scripts use zsh, Swift (`CGWindowList`) and `screencapture` (overlays only). Debug builds capture a
  window with WebKit's `takeSnapshotWithConfiguration:completionHandler:` and AppKit drawing, and keep a covered
  window's page visible with WebKit's private `_setWindowOcclusionDetectionEnabled:` (`dev/snapshot.rs`, through
  Burrow's `burrow_tauri::dev::webkit`).
- Claude Code's locations: `~/.claude` (or `CLAUDE_CONFIG_DIR`), managed settings under
  `/Library/Application Support/ClaudeCode/`, `~/.claude.json`; one module (`claude_paths`).
- Finding `claude` outside its fixed places: one login-shell lookup, `/bin/zsh -l -c 'command -v claude'`, on its
  own thread at start, kept until Reload (`connectors/locate.rs`; only where the real `ClaudeCli` runs).
  `claude mcp list` runs without `ANTHROPIC_*`, `CLAUDE_*`, `ENABLE_CLAUDEAI_*` and `CLAUDECODE` (the terminal
  launcher's list, `terminal/script.rs` `is_inherited`), with a `PATH` of `claude`'s own folder, `~/.local/bin`,
  `/opt/homebrew/bin`, `/usr/local/bin` and the system folders, and `HOME`/`USER`/`LOGNAME` from the home folder
  when missing.
- The file watcher relies on FSEvents (Burrow's `FolderWatch`, `environment/watcher.rs`); Open Project… uses the native folder
  panel (`tauri-plugin-dialog`).
- Launch Claude Code: a temporary `.command` script opened in the chosen terminal app (Terminal, iTerm,
  Ghostty, Warp) with `open -a` (Ghostty: `open -na … --args -e`); the apps are found by their bundles in the
  applications folders (`terminal/apps.rs`, `terminal/system.rs`, [launch.md](launch.md)).
- `NSDateFormatter` for dates in the Mac's region format (`time_format.rs`, through `objc2-foundation`).
- Moving removed items to the Trash with `NSFileManager` (`edits/writer/trash.rs`, through `objc2-foundation`).
- Reveal in Finder (`detail/commands.rs`, `tauri-plugin-opener`'s `reveal_item_in_dir`) and the Item menu's
  Finder wording.

## Common changes

| Goal | Start here |
|---|---|
| A new command or shortcut | `src-tauri/src/bus/`, the menu table in `src-tauri/src/menu/items.rs`, page commands in `src/commands/`, [commands.md](commands.md) |
| A new setting | the `Settings` model in `src-tauri/src/store/settings/`, a page in `src/settings/` registered in `src/settings/pages.tsx` (`registerSettingsPage`, `src/registry/settingsPages.ts`) |
| A new Tauri command | the feature's `commands.rs`, `handlers.rs`, `src/api/index.ts`, `src/test/apiMock.ts` |
| A new CLI subcommand | `src-tauri/src/cli/`, `src-tauri/src/remote/` |
| A new color | a token in every palette under `src/styles/palettes/` |
| A new item type | `src-tauri/src/scan/`, the type table (`ItemType` in `src-tauri/src/scan/item.rs`), its color token in every palette |
| A new Claude Code location | `src-tauri/src/claude_paths/`, the demo world in `src-tauri/src/test_support/demo/` |
| A new kind of edit | `src-tauri/src/edits/plan/`, its review in `src/review/` and `src/editing/` |
| Upgrading Burrow | the tags in `package.json` and `src-tauri/Cargo.toml`; Burrow's `docs/adopting.md` → Upgrading ([architecture.md](architecture.md#upgrading-burrow)) |

## Conventions to keep

- Rust owns the logic; the page renders. IPC only in `api.ts` files; types generated with ts-rs.
- Small feature modules; split files over ~400 lines.
- No color literal outside the palettes; the native look of `ux.md`.
- Tests through public interfaces only; test code written and run by the agents.
- Debug is a separate app on demo data; nothing in the repo carries real data.
- Docs by file and symbol, never by line number; one ADR per decision, updated when it changes.
