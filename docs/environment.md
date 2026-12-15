# Environment and cost

`src-tauri/src/environment/` turns a [scan](scan.md) into the open environment: which items load, what each
costs, what a new session costs, and which profile and project are open. `src-tauri/src/cost/` is the estimator.
Both cores are pure; files are read at the edges (`session.rs`, `profiles.rs`, `watcher.rs`).

## Resolving (`environment/mod.rs`, `rules.rs`)

`resolve(&Scan, &ResolveContext) -> Environment`. `ResolveContext` carries the profile and project as the page
shows them, the `cost::Budget` from Settings (`Settings::budget`: the core share, the warning threshold and the windows
with bars) and what the profile's `.claude.json` keeps for the project.

- **Settings precedence** (`rules::setting_text`): settings files of User < Project < Project (Only You) <
  Managed; the last that sets a non-blank value wins. `model` and `outputStyle` come from here.
- **MCP approval**: servers of the project's `.mcp.json` load only when approved: named in
  `enabledMcpjsonServers` of any settings file or of `.claude.json` → `projects.<path>`, or all of them with
  `enableAllProjectMcpServers: true`. Others are `NeedsApproval`. (Servers turned down with
  `disabledMcpjsonServers` never reach the environment; the scan leaves them out.)
- **Output style**: only the style the `outputStyle` setting names (its slug or name, ignoring case) loads; the
  others are `InactiveStyle`. Without the setting Claude Code uses its built-in default and no style item loads.
- **Shadowing** (`rules::shadow`): among items that would load, same-named items (slug, ignoring case) compete
  by source; the loser is `Shadowed` with `shadowed_by` = the winner's id. Plugin items are named `plugin:item`
  and never collide; CLAUDE.md files, rules, hooks and settings load side by side.

| Competing | Winner first |
|---|---|
| Skills and commands (one name space; a skill beats a command of the same source) | Managed, User, Project, Synced |
| Agents, output styles | Managed, Project, User |
| MCP servers | Managed, Project (Only You), Project, User |

- **Switched off** (`switched_off.rs`, before the rules above count): the items of a plugin that is off are
  `PluginDisabled` ("Plugin turned off in User settings", the settings file that decides); a connector named in
  the project's `disabledMcpServers` (`.claude.json`) is `Disabled` ("Turned off for this project in /mcp"); a
  connector `claude mcp list` didn't report connected is `Unavailable` with a reason for its health (needs
  authentication, failed, pending, disabled, unknown). Their reason is `state_reason`; rows show them dimmed with
  no figure (`ItemState::is_off`), the detail's fact row says "Not loaded into context". `EnvItem::cost` keeps
  what they would cost, for the session preview's "turn on" ([overview.md](overview.md#the-session-preview-preview)).

`EnvItem` is an item as rows need it (no body, no imports): identity, source with its label, name, slug, path,
description, rule globs, `readOnly`, `notice`, `origin`, `modified`, `cost`, `state` (`active`, `shadowed`,
`needsApproval`, `inactiveStyle`, `unavailable`, `disabled`, `pluginDisabled`), `shadowedBy` and `stateReason`. `loads_every_session` says it is active and costs something
in every session.

## Cost (`cost/`)

`estimate(text, ContentKind)`: characters ÷ characters per token, 3.6 for prose (Markdown, descriptions) and 3.0
for structured text (JSON, command lines); blank text is 0, anything else at least 1. `item_cost(item,
&CostContext)` is what an item costs when it loads:

| Type | Every session | When used |
|---|---|---|
| CLAUDE.md | its text with every loaded import | a project subfolder's CLAUDE.md, instead |
| Rule | without `paths`: text with imports | with `paths`, instead |
| Memory note | the index (`MEMORY.md`): its first `MEMORY_INDEX_LINES` lines with imports | the other notes |
| Skill | `- name: description`, unless `disable-model-invocation` | the body |
| Command | `- /name: description`, only with a frontmatter description and without `disable-model-invocation` | the body |
| Agent | `- name: description` | the prompt (body) |
| Output style | its body (counted only while it is the active style) | – |
| MCP server | `name: target` (the tool names Claude Code lists; tool definitions are only known once it runs) | – |
| Hook, settings file | – | – |

`totals(loaded, core) -> Totals`: the every-session sum with the core share, the when-used sum, every
`Category` in list order (Claude Code core, Context files, Memory, Skills, Agents, Output style, MCP; categories
at 0 stay), the share of the smallest window and `warning` above `WARNING_TOKENS` (30 000).
`Totals::within(&Budget, window)` measures them against Settings and the window a session gets: `windows` (that
one window), `context` (`2.6% of context`, one decimal below ten percent) and `warning` above `warnAbove`
(`warn_above` keeps the threshold for the overview's words). Only `Active` items count. Rust formats the numbers:
`format_tokens` (`≈ 9.9k`, `≈ 18k`), `compact` (`200k`, `1M`), window percentages (`9%`, `<1%`). The overview,
the donut and the session preview build on these totals ([overview.md](overview.md)).

### What a session runs with (`measure.rs`)

`Measure::new(model setting, Option<&Observed>, &Budget)` decides what `resolve` measures with
([ADR 0043](adr/0043-session-logs-measure-what-sessions-really-use.md)); `Environment.measure` keeps it:

- **Model**: the one the latest session ran on (`sessions::Observed`), else the winning `model` setting, else
  Claude Code's default (`model_line`: "Model: claude-opus-5-5 · last session", "Model setting: opus").
- **Window**: 1M for a `[1m]` model setting or when a recent session on the model carried more than 200k,
  else Settings → Claude Code's `contextWindow` (`Budget.default_window`; `window_note` says which).
- **Core**: `Observed.core_tokens`, what the open project's latest session started with less its first prompt and
  what its own log shows for the instructions files, listings and MCP tool names (`sessions::measured_core`; none
  below 2 000), so it doesn't follow the items as they change; else `coreTokens` in `settings.json` (default
  `DEFAULT_CORE_TOKENS`, 16 000; at most `MAX_CORE_TOKENS`; `set_core_tokens`). `core_note` says which, beside the
  core in the overview and the session preview.

The threshold is `warnAbove` (`set_warn_above`), the fallback window `contextWindow` (`set_context_window`).

## Profiles and projects (`profiles.rs`, `selection.rs`)

- `profiles::discover`: the Default profile (`~/.claude`, even before it exists), then sibling folders
  `~/.claude-<name>` / `~/.claude_<name>` holding `settings.json`, `CLAUDE.md`, `projects` or `plugins`, by
  name, then the extra folders that still exist. `ProfileSources` (`AppState::profile_sources`) names the extra
  ones in order: the launching environment's `CLAUDE_CONFIG_DIR` (`AppState::launch_profile`; absolute folders
  only, never while a made-up world is read), the folders added in Settings → Profiles (`extraProfileDirs` in
  `settings.json`) and the profiles in `recents.json`; `AppState::profiles` is every profile. `entries` words
  them for Settings → Profiles (`ProfileEntry`: origin Default, Sibling, Environment, Added or Recent, a note,
  `removable` for added and recent ones); `checked_new_profile` refuses a missing folder and one already listed.
- Projects (`selection.rs`): `recent_projects` lists the recent projects that still exist, then the ones the open
  profile ran Claude Code in (`profile_projects`: `.claude.json` → `projects`, newest `lastStartTime` first,
  folders that are gone left out), each once (`known_projects`). The project pop-up, the `:` palette and the
  places of New Item, Duplicate and Move (`AppState::known_projects`) use them. `ProfileInfo`: path, name (`Default`, `Work`),
  `~`-path, `isDefault`.
- `Selection` (profile folder + optional project) is restored on start from `environment.json`
  (`store::open_environment`); before the first choice it is the Default profile with the most recent project.
  A profile folder that is gone falls back to the Default profile, keeping the project; a project folder that
  is gone leaves no project.
- Opening another environment (`select_project`, `select_profile`, Open Project… ⌘O, File → Open Recent, Close
  Project and Profile from `switching.rs`, which let the page ask about unsaved changes first; `lifecycle::open`) saves
  `environment.json`,
  puts the project (and a non-default profile) first in `recents.json`, re-arms the watcher, sets the writer's
  `WritePolicy` for every known profile, asks `claude mcp list` in the background unless its answer is kept and
  emits `environment_changed` (`selection`). The Tauri commands do this on a blocking thread
  (`commands::blocking`), as do the commands that save the settings, `ui.json` and `recent-items.json`: a save
  syncs to the disk and never holds the main thread.

## The open environment (`session.rs`)

`EnvironmentState` (in `AppState`) holds the selection, the scans of the last `KEPT_SNAPSHOTS` (8) selections
and the `claude mcp list` answers (`listings.rs`). `get_environment` runs on a blocking thread: it scans the files
when no scan of the open selection is kept, then resolves with the current core share (`with_context` hands out
the scan and the `ResolveContext` instead, for the session preview). One scan runs per selection at a time: the
page's reads after an `environment_changed` wait for the scan the first one started instead of each scanning
(`ScanSlot`, a `Condvar`). A scan that started before an invalidation isn't kept. Any file change drops every kept
scan. Opening a selection again shows its kept scan at once; since only the open environment's folders are
watched, `lifecycle::open` also scans it again on its own thread (`revalidate`) and emits `environment_changed`
(`files`) when the files changed meanwhile.

The read never waits for `claude mcp list`. `Listings` keeps the answers of the last `KEPT_LISTINGS` (8)
selections, most recently used first, and which selections are being asked for. A scan of a selection with a
kept answer adds its Connectors at once; without one they are pending (`Environment::connectors_pending`): the
sidebar lists Connectors with the note "Checking MCP servers…" (`list::labels::CONNECTORS_PENDING`), selecting it
shows that note instead of "No items here.", and the totals leave the Connectors out. `lifecycle::list_connectors`
(on start for the restored selection, on every `open`, on Reload, and after a plan changed `.claude.json` or
`.mcp.json`: `lifecycle::servers_changed`, so a removed server doesn't linger as a connector) takes a claim (`claim_listing`: none while an
answer is kept or one is on its way, so at most one ask per selection) and runs
`EnvironmentState::list_connectors` on its own thread. Its answer is kept; while that selection is still open,
the kept scan gets the Connectors added (a scan in progress is dropped) and `environment_changed` (`connectors`)
makes the page read again, totals included. Switching back to a selection within the last eight shows its
Connectors at once. File changes drop the scan but keep the answers; Reload (⌘R, `environment:reload`,
`reload_environment`) drops both (an answer still on its way from before isn't kept), asks again and emits
`environment_changed` (`reload`).

## The watcher (`watcher.rs`)

`EnvWatch` watches the profile, project and managed folders recursively (Burrow's `burrow_core::watch::FolderWatch`,
FSEvents) and, after 300 ms of quiet or 2 s into a burst that keeps going (`QUIET`, `MAX_WAIT`), drops the scan and emits
`environment_changed` (`files`). `WatchPlan::is_relevant`
keeps it from firing on Claude Code's busy files: in the profile only `CLAUDE.md`, `settings.json`, the item
folders, `plugins/`, `remote-settings.json`, `policy-limits.json` and the project's memory folder; in the
project `.claude/`, `.mcp.json` and CLAUDE.md files outside hidden, dependency and build folders
(`scan::SKIPPED_FOLDERS`); everything in the managed folder; plugins installed outside the profile (a local
marketplace, a folder in development), everything in them but `.git` and dependency or build folders, which
are also left out below the profile's `plugins/` (its marketplaces are git checkouts). A change of the profile or
project folder itself (moved, renamed, deleted) counts. Changes are reported by real path, so the plan also
matches its folders with their links resolved (a linked `~/.claude`, a project opened as `/tmp/demo`). Not
watched: `.claude.json` (Claude Code rewrites it all the time) and parent folders' CLAUDE.md files; Reload picks
them up. Reload also asks the login shell for `claude` again where that lookup runs ([adapting.md](adapting.md)).

## Commands

`commands.rs` holds thin wrappers, `switching.rs` the menu bar's and palette's switches ([commands.md](commands.md)); `lifecycle.rs` does the work (`start` at launch, `open`, `reload`, `applied`
after a reviewed change was written, [editing.md](editing.md)) and emits `environment_changed` (`EnvironmentChange`).

| Tauri command | Does |
|---|---|
| `get_environment` | The open `Environment` |
| `select_project(path \| null)` | Opens a project in the open profile, or closes it; `not_found` for a missing folder |
| `select_profile(path)` | Opens a profile, keeping the project |
| `list_profiles` | Every profile |
| `profile_entries` | Every profile for Settings → Profiles, with where it was found |
| `choose_profile_dir` | Add Folder…: the folder panel; the chosen folder is added to `extraProfileDirs`, `settings_changed` |
| `remove_profile_dir(path)` | Takes an added or recently opened profile off both lists and forgets its recently opened items (`recent-items.json`), `settings_changed` |
| `recent_projects` | Recent projects that still exist, then the profile's from `.claude.json` |
| `reload_environment` | Scans again |
| `list_view(query)` | The sidebar's groups and the list's sections |
| `selection_summary(query, sidebar, row \| null)` | The status bar's line about the shown row, else the sidebar's page or group |
| `get_ui_state` / `save_ui_state(ui)` | How the main window was left |

Bus commands: `project:open` (Open Project…, ⌘O in File; the folder panel starts in the demo world's projects in
debug builds) and `environment:reload` (Reload, ⌘R in View).

## The list (`src-tauri/src/list/`)

`list::build(&Environment, &Scan, &[Location], &ListQuery) -> ListView` is pure; `list::view_for` reads the
locations' folders in Files mode and runs it; `list_view` calls that on a blocking thread through
`environment::commands::with_scan` (the open environment, its scan and the selection). `ListQuery`:
`mode` (Sources / Types / Files), `group` (a source key, a type id or a location key; none lists everything),
`search` (every word in the name, slug, description or source; in Files mode the path too) and the
`everySessionOnly` and `sortByCost` switches.

- **Scope** (`group_scope.rs`, `scope.rs`, `tally.rs`): `view_for` adds `ListView.scope` for a selected group,
  which the detail pane shows while no row is (`group_summary`): its `kind` (`Source`, `Plugin`, `Type`; the kind
  line and the facts table's name), title, a `lead` that says what it is ("From your Claude account; read-only",
  "Your user settings in ~/.claude, for every project", a plugin's description, how a type loads), the facts Items,
  Every session and When used (`group_tally`; "Nothing in context" for only hooks and settings files), a plugin's
  facts after them (status, version, marketplace and its source, install scope, each settings file's switch,
  folder; `scope_summary`), and for a source or location the `files` its items are read from (`~` paths, the first
  12, then "and N more"). `group_tallies` (`tally.rs`) counts each Sources or Types group before any search or
  filter; the overview's tables read it too.
- **Sidebar** (`sidebar.rs`): `ListView.all` is the All Items row (All Locations in Files mode, key `all`, the
  `SidebarSelection::All` the sidebar selects by default) with the groups' counts and costs summed; it lists
  everything by the mode's own groups, like Environment and Session Preview. Sources lists the sources with items, User always
  (titled with its profile, "User (Default)", in Files mode too) and both project sources while a project is open,
  in the prototype's order (Managed, Synced, Connectors, User, Project, Project (Only You), Memory), plugins under
  "Plugins" (a plugin that is off `dimmed`, `off` in its count slot); Types lists the types of `TYPES` the environment has items of, plus the selected one (the Go
  jumps address types by id, so a hidden type is still reachable); Files lists the locations. Counts follow the
  search and the filter and stay at 0; sorted by cost they show the every-session cost instead.
- **Header** (`header.rs`): `ListView.title` is the selected group's label, else the All row's ("All Items",
  "All Locations"); `subtitle` counts the selection's scope before the search and the filter narrow it, so it stays
  put while typing: "9 of 16 load every session · 5.3k tokens" ("3 items" when only hooks and settings files are
  in it), "268 files" in Files mode.
- **Sections** (`sections.rs`): a group's items by the other dimension (Sources → by type, Types → by source),
  everything by the mode's own. A group note shows only when it adds something: what a source is
  (`labels::section_note`; none for User and Project, whose folders the title bar and Files mode show), and the
  load text two or more rows without their own description share (`lines::shared_note`), which those rows then
  leave out. Sorted by cost,
  one flat section, most expensive first, ties by name ignoring case. CLAUDE.md files, rules and memory notes nest their imports below them.
  `nested_imports` walks an item's imports depth first with their row ids (`import_row_id`); the detail pane, the
  overview and the session preview walk them the same way.
- **Rows** (`rows.rs`): the file or folder it stands for (`path`), the cost `category` (an import's is its parent's,
  a file's its first item's; none for folders, hooks, settings and files nothing loads; the donut's highlight
  dims by it), name, the slug muted (left out when it repeats the name; sorted by cost the source first), one figure
  (every session; none for what never reaches the context), `whenUsed` for the selected row, and `dimmed` for rows
  that don't load. `description` is the second line (`lines.rs`): the reason first (the winner named for a shadowed
  item), then the description, an MCP connector's status from `claude mcp list` ("claude.ai connector · Connected",
  "Built-in · Failed to connect · <issue>", `warning` set for a failed one), a settings file's top-level keys (its
  scan description), or how the type loads ("Loads when Claude works with src/**/*.ts"). Imports and folders have
  no second line. `reason` (not sent) feeds the command line's reports. `newFile` marks the Files mode file and
  folder rows New File… can start from (`Location::takes_new_files`: the owner's profile, a project's `.claude` or the
  memory folder; `edits::ops::new_file` checks again); the list's + button, File → New File… and the row menu follow it. `places` says which group and row stand for the row in each mode, so the
  selection follows a mode switch.
- **Files** (`files.rs`, reads folders): each source's folder with every file in it that matters: Managed, Synced
  (`skills/synced`, `plugins/synced`), User (the profile's top files, item folders and `hooks/`), Project (`CLAUDE.md`,
  `.mcp.json`, `.claude/` but the local settings), Project (Only You), Memory, each enabled plugin, plus every
  item's own and extra files, with each file's size. Hidden and dependency folders and `.jsonl` logs are left out.
  Folders come first; sorted by cost, every file names its folder. A file row's `load` (`Load::EverySession` / `WhenUsed`, none for neither) is the Files mode
  dot. An item's file says "Skill · Every session" (its types and how it loads) and shows its tokens; a file no
  item stands for shows its size and its role (`roles.rs`, `FileRoles`): "Imported by CLAUDE.md · Every session",
  "Run by the PreToolUse hook" (an active hook's command names it whole, below `~`, `$HOME`, `$CLAUDE_PROJECT_DIR` or
  `$CLAUDE_PLUGIN_ROOT`), "Part of skill Release notes · read when the skill needs it" (text; ◌) or "· used when
  the skill runs it", else "Not loaded automatically; Claude reads it only when pointed to it" (`NOT_LOADED`). The
  detail of such a file says the same (`list::file_role`).

- **Summary** (`summary.rs`, [ADR 0038](adr/0038-the-status-bar-shows-the-selection-and-key-hints.md)): `selection_summary` words the status bar's line. An item:
  its every-session tokens and "+x when used" ("+x in its own context" for an agent), a CLAUDE.md file, rule or
  memory note with imports its own tokens "(+x imported)" and the side it loads on, an item that doesn't load the
  reason (as its row); an import its own tokens or problem and "imported by" the file that imports it; a file its
  location and what its items cost; a folder its location and file count; a sidebar group its every-session
  cost (`SidebarGroup.tokens`, not sent to the page) and count with the search and the filter; Environment and
  Session Preview the total with the core share.

`ui.json` keeps the mode, the sidebar selection (`environment`, `sessionPreview`, `all`, or a `group` with its
key; All Items without a saved one), the selected row, the filter and the sort (`get_ui_state`, `save_ui_state`).

## The page

`src/queries/useEnvironment.ts`: `useEnvironment`, `useProfiles`, `useRecentProjects`; `useListView.ts` keeps
the last list while the next loads. `useEvents.ts` makes all four stale on `environment_changed` and the
environment and the list on `settings_changed`. The status bar (`shell/StatusBar.tsx`) shows the selection's summary
(`queries/useStatusBar.ts`, read again on both events), the every-session total with its share of the context
(`shell/EnvironmentTotal.tsx`, the window shares and the model in its tooltip; the warning tone above the threshold;
the session preview's change while it leaves sources out) and the key hints (`status_hints`, [commands.md](commands.md)).
