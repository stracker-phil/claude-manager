# Data

What Claude Manager reads, what it keeps itself, and the one path by which it writes Claude Code's files.

## App data: JSON stores

`src-tauri/src/store/` ([ADR 0012](adr/0012-json-files-only-no-database.md), [ADR 0013](adr/0013-json-stores-repair-themselves-on-load.md)). Every file lives in the config dir (0600 files in
a 0700 dir) and goes through `JsonStore` over `JsonFile`:

- `JsonFile`: a missing file loads the defaults; an unreadable or unparsable one is moved aside as
  `<name>.<UTC timestamp>.corrupt` and never saved over when that fails; saves write a synced temp file and
  rename it; the temp file has a random name (`<name>.<uuid>.tmp`) and is created new, so nothing planted at a
  predictable name is written through; the folder is synced after the rename. Both come from Burrow
  (`burrow_core::json_file`, `burrow_core::json_store`); a failed save maps to `AppError` (`Io`, or `ReadOnly`).
- When `settings.json` or `keybindings.json` was moved aside at launch, Settings → Status shows a "Reset at
  launch" row naming the kept copy (`SettingsStore::reset_at_launch`, `AppStatus.reset_at_launch`).
- `JsonStore<T>`: the value in memory, each `update` saved before it takes effect (a failed save keeps the old
  value); `open_with` repairs the loaded value; `in_memory` never touches the disk.
- `lenient` / `lenient_list` (`burrow_core::lenient`, re-exported as `store::lenient`): a field of the wrong shape loads as its default instead of
  failing the file.

| File | Module | Holds | Repair |
|---|---|---|---|
| `settings.json` | `store/settings/` (`SettingsStore`) | appearance, Claude Code's core share (`coreTokens`), the warning threshold (`warnAbove`, `set_warn_above`), the context window a session gets when the session logs don't show it (`contextWindow`, `set_context_window`; the IPC type lists every window as a `ContextWindowChoice` with its label and `selected`; `store/settings/windows.rs` holds it and the threshold), the terminal app (`terminal`), whether the usage log records (`recordUsage`, `set_record_usage`, on by default), the profile folders added in Settings → Profiles (`extraProfileDirs`, not part of the `Settings` IPC type; `extra_profile_dirs`, `add_profile_dir`, `remove_profile_dir`) | unknown appearance → System; a core share of the wrong shape → 16 000, above `MAX_CORE_TOKENS` → the maximum; a threshold of the wrong shape → `cost::WARNING_TOKENS` (30 000), outside `MIN_WARN_ABOVE`–`MAX_WARN_ABOVE` → the nearest end; a window Claude Code doesn't offer → 200k; unknown terminal → Terminal; `recordUsage` of the wrong shape → on; profile folders: entries that are no string, not absolute or repeated dropped |
| `keybindings.json` | `store/settings/keybindings.rs` (on Burrow's `KeybindingsStore`) | shortcut overrides (`null` = no key), keys in the stored form (`Mod+Shift+K`); a menu item's key equal to its default (the menu table, `KeyDefaults`) is no override | a file that is no JSON object moved aside; entries that are no string or null, blank commands and text that names no single key dropped; ids trimmed, keys normalized |
| `recents.json` | `store/recents.rs` (`RecentsStore`) | recent projects and profiles, most recent first | no absolute path, repeats and entries beyond `MAX_RECENTS` dropped |
| `recent-items.json` | `store/recent_items.rs` (`RecentItemsStore`) | per environment (profile + project) the item ids opened last, most recent first, for Go To | environments without an absolute profile or without items, repeats, blank ids and entries beyond `MAX_ITEMS` / `MAX_ENVIRONMENTS` dropped |
| `ui.json` | `store/ui.rs` (`UiStore`) | sidebar hidden, sidebar mode and selection, selected row, every-session filter, sort by cost (`get_ui_state`, `save_ui_state`); beside them the review's layout (`review_layout`, `set_review_layout` in `list/commands.rs`) and the pane widths (`paneWidths`, `store/panes.rs`, each kept within its limits; `pane_layout`, `set_pane_widths`) | wrong shapes → defaults |
| `environment.json` | `store/open_environment.rs` (`OpenEnvironmentStore`) | the open profile and project, reopened on start ([environment.md](environment.md)) | paths that are not absolute → none |

`SettingsStore` reads both of its files as one `Settings` (the IPC type stays the same).

Beside the stores, `history/` keeps what each applied plan replaced: a 0700 folder per entry with `entry.json` and
the content before, written into a temp folder and renamed into place, at most 200 entries for 30 days
([history.md](history.md)).

## Claude Code's files: `claude_paths`

`src-tauri/src/claude_paths/` names every place Claude Code keeps files; no other module builds such a path.

- `ClaudePaths`: the home and the managed folder. `real(home)`, `in_world(root)` (a made-up world: `home/`,
  `managed/`), `demo(root)` (a world with the managed folder at `home/Library/Application Support/ClaudeCode`,
  so all of it is under the home and shows as `~`, [ADR 0042](adr/0042-the-demo-world-lives-under-its-home.md)),
  `for_build(config_dir, home, real_claude)` (release: real; debug: `demo` in `<config dir>/demo-world/`, or the
  real places read-only with `CLAUDE_MANAGER_REAL_CLAUDE=1`), `read_only_roots(profiles)`. Its home is the one
  `tildify(home, path)` (in this module, re-exported by `environment::profiles`) writes as `~` everywhere the
  app shows a path.
- `Profile`: a config folder (`~/.claude` is the default): `CLAUDE.md`, `settings.json`, `rules/`, `skills/`,
  `agents/`, `commands/`, `output-styles/`, `plugins/` (`installed_plugins.json`, `known_marketplaces.json`), `projects/<encoded>` (`project_dir`: the session logs) with its `memory/`,
  synced skills and plugins (`skills/synced/`, `plugins/synced/`), `remote-settings.json`,
  `policy-limits.json`, and `.claude.json` (in the home for the default profile, inside the folder otherwise);
  `config_dir_env()`.
- `ProjectPaths`: `CLAUDE.md`, `.claude/CLAUDE.md`, `CLAUDE.local.md`, `.claude/settings.json`,
  `.claude/settings.local.json`, `.mcp.json`, the `.claude/` item folders, `ancestor_claude_mds()` (parent
  folders up to `/`, or up to a made-up world's root so the debug build never reaches the real home).
- `ManagedPaths`: `managed-settings.json`, `managed-settings.d/`, `CLAUDE.md`, `managed-mcp.json`, `.claude/`.
- `ItemDirs`: the rule, skill, agent, command and output-style folders of a `.claude`-shaped folder;
  `PluginPaths`: a plugin's manifest, `hooks/hooks.json` and `.mcp.json`.
- `encode_project`: a project folder as Claude Code names it under `projects/`; in a made-up world its root
  stands in for `/` (`-home-Projects-northwind-notes`), so the name never carries the debug data folder.

What the scan makes of these files: [scan.md](scan.md).

### Session logs: `sessions/`

Claude Code's log of each session (`<profile>/projects/<encoded>/<session>.jsonl`), read in place and never
written, best effort ([ADR 0043](adr/0043-session-logs-measure-what-sessions-really-use.md)). `log::summarize(lines) -> SessionLog`: title (`ai-title`), first
prompt and its tokens, first and last timestamp, the model of the first answer (`<synthetic>` ones skipped), the
branch, `start_tokens` (the usage of the first answer: input plus cache tokens; none when a compaction came
first), `peak_tokens` (the fullest request, a compaction's `preTokens` included), compactions, prompts and
answers; sidechains and unknown lines are skipped. `LogCache` keeps summaries while a log's size and modification
time stay (`EnvironmentState` holds one), reads a log over 24 MB only at its start and end and skips tool
results. `observe(profile, project) -> Observed`: the model of the project's latest log that has one (any
folder's without a project), `large_window` when one of the project's or the profile's 12 latest logs on that
model carried more than 200k, `start_tokens` less the first prompt and `core_tokens` (`measured_core`: that less
`listed_tokens`, what the first request's instructions files, listings and MCP tool names carried) only with a
project. `transcript::read`
reads one log in full for the Sessions page: prompts (slash commands as `/name args`), answers, tool calls with
what came back (cut at 600 characters), compactions, the last 2 000 entries; and what the first request carried
by category (the instructions files, AutoMem as Memory, the skill and agent listings, MCP tool names and server
instructions; the rest of the measured start is Claude Code's core). `turns::turns` groups it into turns: a
prompt, its steps (in-between answers and tool calls, MCP tools as `server › tool`), the closing answer and an
activity line (files read and edited once each, commands, searches, web lookups, agents, MCP calls, other steps,
and the time from the prompt to the last answer); a compaction ends a turn. `export::Export` shares a range of
turns at a level with `redact::Redactor` applied (the home folder and its encoded form as `~`, `[email]`,
`[secret]` for key prefixes, long mixed-case runs and `password=`-like values) as Markdown, HTML or the card
(`card.rs`, 92 columns, at most 160 lines for an image). `text.rs` folds long prompts, answers and results and
counts a paste as one row; the HTML page opens and closes them in place, marks up Claude's Markdown (tables
included) and colors code blocks with `syntect` (`html/lines.rs`, `html/table.rs`, `html/highlight.rs`;
[ADR 0046](adr/0046-exported-pages-fold-long-text-color-code-and-render-tables.md)); exports are written where the save panel says
([ADR 0044](adr/0044-session-exports-are-written-where-the-owner-chooses.md)). Each scan reads `observe`
once (`session.rs`); what the environment makes of it: [environment.md](environment.md#what-a-session-runs-with-measurers).

## Writing Claude Code's files: `edits::writer`

`FileWriter` (`src-tauri/src/edits/writer/`) is the only code that writes them ([ADR 0007](adr/0007-one-write-path-for-app-data-and-claude-code-files.md)). Plans
([ADR 0015](adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)) hand it `FileChange`s:

| Change | Does | Refused with |
|---|---|---|
| `Create` | writes a new file and its folders (temp file, then a hard link, so nothing is replaced) | `conflict` when the file exists |
| `Write` | replaces the content, keeping permissions; a symlink keeps its target | `conflict` when the file is gone or no longer matches `expected` |
| `Delete` | removes the file | `conflict` as for `Write` |
| `Rename` | moves the file, creating the target's folders | `conflict` when the source changed or the target exists |
| `Copy` | a new file with the bytes and permissions of another (a skill's other files); only the target is checked against the policy, so the source may be read-only | `conflict` when the source changed or the target exists |
| `Trash` | moves a file, or a folder with everything in it, to the writer's `TrashBin`: the Mac's Trash, or a folder of the app's own in debug builds and tests ([ADR 0047](adr/0047-removed-items-go-to-the-trash.md)) | `conflict` when a listed file changed or is gone, or the folder holds a file the change doesn't list |
| `RemoveDir` | removes a folder holding nothing but Finder's `.DS_Store`; a folder that still holds something stays | never |
| `Restore` | puts a removed file back: a new file with the bytes of the content the history kept and the permissions it had (Revert) | `conflict` when the kept content changed or the target exists |

`expected` is the `Fingerprint` (length and hash) of the content the plan was made from. `FileWriter::check`
asks the policy without writing (the editor's Edit button and plans use it); `FileWriter::precheck` asks whether a
whole change would go through now (policy, fingerprints, targets still free), also without writing. What builds the changes:
[editing.md](editing.md). Changes to one file
run one at a time. `WritePolicy` refuses relative paths and `..` (`invalid`), paths inside the managed folder,
a profile's plugins or its synced skills (`read_only`, also through symlinks), and every write while a debug build
reads the real files (`WritePolicy::for_paths`). Inside `plugins/`, the install list and `plugins/cache` stay
writable for Uninstall Plugin… (`ClaudePaths::plugin_install_paths`,
[ADR 0048](adr/0048-uninstalling-a-plugin-is-a-plan.md)), unless a link leads out of them. `set_policy` follows the open environment: every discovered
profile's plugins and synced skills are read-only.

## Outside programs

- `connectors::McpList`: the text of `claude mcp list` for a profile and project. `ClaudeCli` finds the
  installed `claude` (fixed places, else a login shell's answer, `connectors/locate.rs`) and runs it as in a fresh
  terminal with the profile's `CLAUDE_CONFIG_DIR`, stopping it after 90 seconds ([adapting.md](adapting.md)).
  Listing starts the servers it checks, so it runs in the project only when the profile's `.claude.json` says
  the owner accepted Claude Code's trust dialog for it or a folder above it (`is_trusted`), else in the home
  folder, where a project's own `.mcp.json` isn't read; the
  stand-in (`test_support::fakes::StandInMcpList`) prints the demo world's connectors in the same format, the
  claude.ai ones connected, needing sign-in, failed and pending.
- `terminal::TerminalLauncher`: starts a session for a `LaunchRequest` and says when none can start.
  `SystemTerminal` opens a self-deleting `.command` script in the chosen terminal app
  ([launch.md](launch.md)); `test_support::fakes::RecordingLauncher` records requests, in the debug build to
  `launches.jsonl` in the data folder.

`lib.rs` `sources` picks them per build (`state::Sources`); see [testing.md](testing.md#demo-data).

## The demo world

`src-tauri/src/test_support/demo/` ([ADR 0022](adr/0022-the-debug-build-is-a-separate-app-on-demo-data.md)): `files.rs` maps the files in `demo/files/` (neutral
names, so Claude Code never loads them in this repo) to their places, `generated.rs` writes the files that name
absolute paths (`.claude.json`, `installed_plugins.json`). `DemoWorld` tells where each part is; every part is
under the world's `home/`, so the debug app shows each path with `~` ([ADR 0042](adr/0042-the-demo-world-lives-under-its-home.md)). Contents:

- Default profile: CLAUDE.md with an `@import`, settings.json (model, permissions, env, hooks, enabled
  plugins), two rules (one with `paths`), three skills (one with extra files, one with unparsable
  frontmatter), two agents, a legacy command, an output style, user MCP servers in `.claude.json` (which also
  switches on the built-in Chrome server, records when each project last started, switches the claude.ai Example
  Drive connector off for acme-api and names Harbor Site and a project whose folder is gone), memory notes for
  Northwind Notes (one 90 days old), the review-kit plugin (a skill and an agent), the lint-helpers plugin
  installed outside the profile in `~/Developer/lint-helpers` and turned off in the user settings (a skill, a SessionStart
  hook), and `known_marketplaces.json`.
- Sandbox profile (`home/claude-profiles/sandbox`): CLAUDE.md and settings.json; the seed adds it to
  `extraProfileDirs`, so Settings → Profiles shows an added folder.
- Work profile (`home/.claude-work`): CLAUDE.md, settings.json, a skill, an agent, its own `.claude.json`.
- Managed (`~/Library/Application Support/ClaudeCode`): `managed-settings.json`, CLAUDE.md, and the Default profile's `policy-limits.json` (five restrictions,
  some allowed, some blocked).
- Session logs (`sessions.rs`): three for Northwind Notes on the Default profile (Opus, one compacted at 236k,
  one on Sonnet) and one for acme-api, each file dated by its last entry.
- Projects in `~/Projects`: `northwind-notes` (CLAUDE.md with one working and one broken import, CLAUDE.local.md,
  settings with a SessionStart hook, local settings, a rule with `paths`, a skill, `.mcp.json`),
  `acme-api` (CLAUDE.md, CLAUDE.local.md, local settings with a hook, a rule, an agent, `.mcp.json`) and
  `harbor-site` (CLAUDE.md; only the Default profile's `.claude.json` knows it, not the recents).

The MCP servers in the seeded `.claude.json` and `.mcp.json` files and in the stand-in come from one table,
`test_support::demo::servers`. `seed_first_run` (called from `run` unless `CLAUDE_MANAGER_REAL_CLAUDE=1`)
writes the world, the recents and the added Sandbox profile when its folder is missing; `seed` replaces it
(`claude-manager dev seed --yes`, which also resets the recents and adds the Sandbox profile again).
