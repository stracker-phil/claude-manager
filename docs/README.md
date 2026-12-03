# Claude Manager technical documentation

These docs are for developers and coding agents working on the code. For what the app does and how to
use it, see the [project README](../README.md).

| Page | Covers |
|---|---|
| [architecture.md](architecture.md) | Design rules, process model, data, repository map, webview hardening |
| [commands.md](commands.md) | The command bus, the menu bar, page keys, the palette, Settings and its pages |
| [ux.md](ux.md) | Design language: window, tokens, type, metrics, menus, tooltips, motion, Settings, keys |
| [data.md](data.md) | JSON stores and their repair, `claude_paths`, the file writer, outside programs, the demo world |
| [scan.md](scan.md) | The item model, type table, sources, frontmatter and schema, imports, `claude mcp list` parsing |
| [environment.md](environment.md) | Precedence and shadowing, MCP approval, the cost estimate and totals, profiles and projects, the watcher |
| [overview.md](overview.md) | The environment overview ("Worth a look", breakdown, windows), the donut, the session preview with its layers |
| [navigation.md](navigation.md) | Back and forward, Go To and the project switcher in the palette, recently opened items, the glossary |
| [editing.md](editing.md) | The item and file editor, drafts and frontmatter in place, plans with their diff and cost change, the review sheet |
| [history.md](history.md) | What each applied change keeps, pruning, a file's history, Show Changes and Revert as a reviewed plan |
| [file-operations.md](file-operations.md) | New Item, New File, Duplicate, Move, Rename and Convert to Skill: places, templates, folder moves, landing |
| [reading.md](reading.md) | The detail pane: Markdown as a block tree, the property table, readable settings, imports, the Item menu |
| [launch.md](launch.md) | Launch Claude Code: the command, the `.command` script, the terminal setting |
| [cli.md](cli.md) | The `claude-manager` subcommands, their arguments, output and exit codes, the Launcher contract |
| [testing.md](testing.md) | Unit and integration tests, the test agents, the demo seed, scripts that drive the app, signing |
| [adapting.md](adapting.md) | Identity (names, ids, paths), network hosts, platform-specific code, conventions to keep |
| [adr/](adr/README.md) | Architecture decision records: why the design is the way it is |

Pages for each layer and feature are added with the code they describe, in the same commit.

Suggested reading order: architecture, then the layer you are changing, then adapting.

The rules in [`.claude/rules/`](../.claude/rules/) are binding for changes:
- [`testing.md`](../.claude/rules/testing.md)
- [`commits.md`](../.claude/rules/commits.md)
- [`demo-data.md`](../.claude/rules/demo-data.md)
- [`robustness.md`](../.claude/rules/robustness.md)
- [`plan.md`](../.claude/rules/plan.md)
- [`stable-controls.md`](../.claude/rules/stable-controls.md)
- [`rust-test-conventions.md`](../.claude/rules/rust-test-conventions.md)
- [`ts-test-conventions.md`](../.claude/rules/ts-test-conventions.md)

## Sibling apps and Burrow

Claude Manager is one app of the owner's family and shares their stack, process and look (family catalog: the
`burrow` plugin's `app-blueprint` skill, `../burrow`). Shared code comes from Burrow v0.5.0 by tag, never as a
copy ([ADR 0049](adr/0049-shared-code-comes-from-burrow.md)); upgrading follows Burrow's `docs/adopting.md` →
Upgrading ([architecture.md](architecture.md#upgrading-burrow)). When this repo has no answer yet, look at the
siblings for how a decision plays out (read-only; take code from Burrow, not from them):

| App | Path | Take from it |
|---|---|---|
| Taskboard | `../taskboard` | the newest decisions: scripts, ship-step, demo seed, menus, palette, motion, tooltips, Settings window, status bar, CSP and navigation guard, network gateway, rusqlite |
| Daybook | `../daybook` | the Rust command bus (`docs/commands.md`), extra windows on a native layer, menu-bar app, global shortcuts, local HTTP API, JSON stores with repair |
| TimeTracker | `../timetracker` | SQLite through sqlx, undo as ops, the seeds and showcase, performance tests, socket `watch`, the MCP server |
| DataBee | `../databee` | plans reviewed and applied by id, ports with fakes, inline plugins |
| Launcher | `../project-launcher` | Settings search over every row, Settings → Shortcuts, the CLI contract tests |

Launcher calls Claude Manager: `claude-manager open <folder>` ([cli.md](cli.md#the-launcher-contract), [ADR 0011](adr/0011-launcher-opens-projects-through-the-cli.md)). Claude Manager calls no sibling.
