# The command line

The app binary is the CLI, `claude-manager` ([ADR 0009](adr/0009-the-cli-asks-the-running-app.md)). A second process
parses argv with clap (`cli::parse`), sends one `IpcMessage` over `claude-manager.sock`, prints the reply and exits.
It never reads Claude Code's files itself: every answer comes from the running app's open environment, built by the
same cores the window uses.

## Subcommands

| Subcommand | Message | Starts the app | Does | Prints |
|---|---|---|---|---|
| (none) | `Activate` | yes | Starts the app or brings it forward; `--hidden` without a window | nothing |
| `show` | `Show` | yes | Shows the window without activating the app | nothing |
| `focus` | `Activate` | yes | Shows the window and brings it to the front | nothing |
| `open [<folder>] [--profile <dir>]` | `Open` | yes | Opens the folder as the project in the profile and brings the window forward | nothing; `--json`: `OpenReport` |
| `sources [<filter>]` | `List` | no | — | the list in Sources mode |
| `types [<filter>]` | `List` | no | — | the list in Types mode |
| `files [<filter>]` | `List` | no | — | the list in Files mode |
| `item <type> <name> [--edit]` | `Item` | no | Selects the item in the window; `--edit` opens the editor | its detail |
| `file <path>` | `File` | no | Selects the file in Files mode (a file only an import names: its import row in Sources mode) | its detail |
| `session` | `Session` | no | — | the session preview, every source on |
| `environment` | `Environment` | no | — | the overview: profile, project, totals, windows, model, "Worth a look", the breakdown |
| `launch` | `Launch` | no | Runs `claude:launch` and shows its toast ([launch.md](launch.md)) | how it went |
| `commands` | `Commands` | no | — | every command it can run now (`menu::catalog`): the menus' items in menu order (disabled ones too), the menus' lists (Open Recent, Profile, Source, Location) and the Preview menu's sources where the menus have them, then the bus's other visible commands; one tab-separated line each: id, key (`⇧⌘K`), title, "(unavailable)" while it can't run. `--json`: `[CommandEntry]` (`id`, `title`, `menu`, `key`, `enabled`; `enabled` is null for `page:` commands, which the page enables) |
| `command <id> [<arg>]` | `RunCommand` | no | Runs the bus command `<id>` (`<arg>` appended: a family's argument, `command app:settings: shortcuts`), as its menu item does; `page:` ids run in the main window | nothing |
| `status` | `Status` | no | — | version and whether the window shows |
| `quit` | `Quit` | no | Quits the app | nothing |
| `eval <js>`, `dev seed --yes` | `Eval`, `DevSeed` | no | Debug builds only (scripts/dev) | — |

`--json` (anywhere on the line) prints the reply as one JSON line instead of text. Text is formatted in Rust
(`cli/text.rs`): aligned columns, nesting by indent, the cost before the muted detail.

### Arguments

- **Folders and paths** become absolute against the working directory with `.` and `..` folded away
  (`cli/values.rs`); symbolic links stay, as the shell's working directory keeps them. `open`'s folder and
  `--profile` must be existing folders, checked before anything is sent; a missing one is a usage error (exit 2).
  `open` without a folder keeps the open project; without `--profile` it keeps the open profile.
- **Types** take a type id or an alias, ignoring case (`scan::types::TYPES`): `claude-md` (`claude`, `context`), `rule`,
  `skill`, `agent` (`subagent`), `command` (`slash-command`), `hook`, `mcp-server` (`mcp`, `server`, `connector`),
  `output-style` (`style`), `settings` (`setting`), `memory` (`memory-note`, `note`). The CLI sends the type id.
- **Names** (`item`) may be several words (`item skill release notes`). An item matches when its name, slug, slug
  without a plugin's `plugin:` prefix or id equals the name, ignoring case; of several, the one that loads wins,
  else the first in source order (`navigation::item_named`).
- **Filters** (`sources`, `types`, `files`) may be several words. A filter that is a sidebar group's key or label
  (ignoring case; in Types mode a type alias too) lists that group; any other filter is the list's search
  (`navigation::list_query`). An empty result prints why ("No items match …") and exits 0.

### Exit codes

| Code | When |
|---|---|
| 0 | Done; also an empty list |
| 1 | The app refused: `not_found` (no such item or file, an unknown command id), `invalid` (`--edit` on a row that can't be edited, `launch` while `claude` isn't found, `command` with a command that is off), `conflict` (`open` while the window has unsaved changes). Text: the message on stderr. `--json`: `{"kind","message"}` on stdout |
| 2 | Usage error (clap: unknown subcommand, type or flag, a missing folder), or a subcommand that needs the app while it isn't running ("Claude Manager isn't running") |

`open`, `show`, `focus` and a bare launch start the app when it isn't running: the process then becomes the app
and keeps running until Quit, printing nothing. A request that started the app runs once the app is set up
(`app::take_initial`); its failure shows as a toast in the window, since no terminal waits for it.

## The Launcher contract

Launcher (`../project-launcher`) opens a project's Claude Code environment here through the CLI
([ADR 0011](adr/0011-launcher-opens-projects-through-the-cli.md)). What it uses is pinned by contract tests in
`src-tauri/src/cli/tests.rs`; renaming, removing or retyping a field, or changing an argument, needs the owner's
approval first, and the step's report names what Launcher must change. A new field is compatible.

- `claude-manager open <folder> [--profile <dir>]`
  - `<folder>`: the project folder, absolute or relative to the working directory; must exist (else exit 2,
    stderr names the folder, nothing is started).
  - `--profile <dir>`: the profile's config folder (the `CLAUDE_CONFIG_DIR` value, e.g. `~/.claude-work`; the
    default profile is `~/.claude`); must exist (else exit 2). Without it the open profile stays.
  - App running: switches to that environment, brings the window to the front, prints nothing, exits 0;
    `--json` prints `{"profile": "<abs dir>", "project": "<abs folder>"}`. When it would switch while the window
    has unsaved changes: exit 1, `conflict`, nothing switches.
  - App not running: the process becomes the app with that environment open and does not exit; the caller
    spawns it detached and doesn't wait.
- `claude-manager status --json` → `{"version": "<semver>", "windowVisible": <bool>}`, exit 0; exit 2 with
  "Claude Manager isn't running" on stderr when it isn't.

A debug Launcher calls the debug binary (`Claude Manager (Debug).app/Contents/MacOS/claude-manager`) or a stand-in,
never the release app.

## Code

- `cli/mod.rs`: the clap tree (`Cli`, `Command`), `parse` → `CliOutcome` (`Run`, `Exit`, `Ask`, `Remote`), the
  `IpcMessage` for each subcommand; `values.rs` checks and completes arguments.
- `cli/report.rs`: the replies of the reading subcommands (`ListReport`, `ItemReport`, `SessionReport`,
  `EnvironmentReport`, `OpenReport`, `LaunchReport`), built from `ListView`, `ItemDetail`, `SessionPreview` and
  `Overview`; they are the `--json` output. `reply.rs` turns a reply into text through `text.rs`.
- `ipc/protocol.rs`: `IpcMessage` (tagged `type`, camelCase: `{"type":"item","itemType":"skill","name":"…","edit":false}`)
  and `IpcError` (`{ kind, message }`); Burrow's `ipc` frames them on the socket. A line the running app cannot read
  gets `IpcError::unknown_request()`.
- `remote/mod.rs` dispatches each message (`Remote` is the socket's `Handler`); `remote/places.rs` moves the window (`open`, `item`, `file`),
  `remote/views.rs` answers `sources|types|files`, `session` and `environment`.
- `navigation/lookup.rs`: the pure lookups (`item_named`, `file_row`, `file_target`, `list_query`) and `RowTarget`, the row the
  window selects. The page gets it as `LaunchEvent::Select { target, mode, edit }` (`launch.rs`), held until it
  listens (`launch_listen`); `App.tsx` selects it with Go To's `goToItem` and opens the editor for `--edit`.
- `instance.rs`: asks the running app and prints the reply; a closed pipe (`| head`) ends the output quietly, and an
  answer that is no reply (an older running app, `request_failure` through `ipc::is_unusable_reply`) says to restart it.

To add a subcommand: a `Command` variant with help text (and an example in `EXAMPLES` when useful), its
`IpcMessage` (with `kind`), its arm in `remote::handle`, its text in `reply::render`, and a row in the table above.
