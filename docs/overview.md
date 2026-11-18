# Environment overview and session preview

The sidebar's Environment and Session Preview entries show what the open environment costs as a whole: the
overview with "Worth a look", the breakdown and the context windows, and the preview of what a new session starts
with. The donut of the sidebar's cost summary comes with the overview. Rust builds all of it
(`src-tauri/src/overview/`, `src-tauri/src/preview/`); the page renders it (`src/overview/`, `src/preview/`,
`src/sidebar/CostSummary.tsx`).

## The overview (`overview/mod.rs`)

`overview::build(&Environment, &Scan, home, now) -> Overview` is pure; `now` (milliseconds since the epoch) dates
the memory notes, `home` writes paths with `~`.

| Field | Holds |
|---|---|
| `lead` | "What every new session starts with" |
| `everySession`, `whenUsed` | the totals as the app shows them (`≈ 18k`) |
| `items` | how many items the environment has, loaded or not |
| `windows` | the every-session total as a share of the window a session gets (`Totals::windows`, [environment.md](environment.md#what-a-session-runs-with-measurers)) |
| `model` | the `model` setting that wins, or `DEFAULT_MODEL` |
| `warning` | the total is above Settings → Claude Code → Warn above (`warnAbove`, default `cost::WARNING_TOKENS`, 30 000) |
| `insights` | "Worth a look" (below) |
| `breakdown` | each category with every-session tokens, in list order: tokens, `amount`, `percent` of the total and its items (most expensive first, ties by name); the core has a `note` instead |
| `donut` | the same categories as arcs: `start` and `sweep` as fractions of the circle, clockwise from the top |
| `bySource`, `byType` | the tables (`overview/tables.rs`): one `CostRow` per sidebar group of Sources or Types mode (`list::group_tallies`): label, icon, the group's `mode` and `key` a click selects, `items`, `everySession`, `whenUsed` (`—` for groups of only hooks and settings files), `dimmed` for a plugin that is off; By source starts with Claude Code core (no key, `—` items) |
| `footnote` | that the figures are estimates and where to tune the core share |
| `panel` | the sidebar's context panel (`overview/panel.rs`, `context_panel(totals, &Measure)`): `percent` of the window a session gets with its `caption` ("before you type"), one `WindowBar` for that window ("1M context", "3.1% used", a share of the window per category), `windowNote` (where the window comes from) and `modelLine` ("Model: claude-opus-5-5 · last session", "Model setting: opus") |

A `Link` is a row the overview or the preview points to: a label, a muted detail (the source) and the row's
`Places`. The page selects `places.item` in Sources and Types mode and `places.file` in Files mode while the list
shows that row; otherwise the link is off.

## Worth a look (`overview/insights.rs`, `imports.rs`)

`insights(&Environment, &InsightContext)` lists attention first, then info, then fine; within a tone in the order
below. Each insight has a stable `key`, its `kind`, `tone`, `text` and the `links` it is about (at most five).

| Kind | Tone | When |
|---|---|---|
| `overWarning` | attention | the every-session total is above the threshold of Settings → Claude Code ("… more than 30k tokens, the threshold set in Settings.") |
| `problem` | attention | one per scan problem (unparsable file, broken import, `claude mcp list` failed), the first `MAX_PROBLEMS`, the last naming how many more; linked to the item it belongs to, else to its file (a Files mode row) |
| `largestFile` | attention | the CLAUDE.md file, rule, memory index or output style that loads the most every session, from `LARGE_FILE_TOKENS` (2 000) on |
| `descriptions` | attention / fine | per type (skills, agents, commands) that loads: the items whose description is longer than `LONG_DESCRIPTION_CHARS` (500), longest first; or that all are short enough, the longest named |
| `duplicate` | info | per item that shadows others: how many places define it and which source wins; linked to the winner and the losers |
| `heavyImport` | info | the `MAX_HEAVY_IMPORTS` (2) heaviest loaded imports of files that load every session, from `HEAVY_IMPORT_TOKENS` (500) on, counted with what they import; linked to the import's row |
| `staleMemory` | info | memory notes unchanged for more than `STALE_AFTER_DAYS` (60), oldest first |
| `contextHooks` | info | "N hooks add their output to every session": active hooks on context events (`list::adds_output`), whose output isn't in the estimate |

## The session preview (`preview/`)

`preview::build(&Scan, &ResolveContext, &PreviewSwitches, home) -> SessionPreview`. `PreviewSwitches` holds
`off` (source keys left out: `user`, `plugin:<id>`) and `on` (plugins that are turned off, turned on in the
preview). The scan is resolved again without the items of the sources in `off` and with the plugins in `on`
enabled (`adjusted`), so a same-named item of another source can win instead and the settings that remain decide
the model, the output style and MCP approvals. A key no layer has is ignored. Nothing is written.

- **Blocks** (`blocks.rs`), in the order Claude Code sends them (its session logs show it, [data.md](data.md#session-logs-sessions)): Claude Code
  core (system prompt and tools, `Measure::core_note`), the output style, then what it adds before the first
  prompt: MCP tools, Agents and Skills (skills and commands) as one listing each, the CLAUDE.md files that load
  every session (in source order), rules without `paths`, the memory index, and "Added at session start" (`Varies`:
  the active SessionStart hooks as lines, whose output joins the context and is never run here, the environment
  and date, the instructions of MCP servers that connect). Each block has its category, tokens and `amount`; a
  file's block links to its item. `lines` keep a file's loaded imports and a listing's items as links (the CLI's
  `session` prints them). The Skills block's `note` says when the listing outgrows 1% of the window, where Claude
  Code shortens it.
- **Text** (`content`, `text.rs`): the segments the block's text is made of, built from `Item.body` and
  `Import.text` as Claude Code loads them (`scan::without_block_comments`: block HTML comments left out): `text`;
  `imported` (an `@path` that loaded, the first time the block references it: the reference as written, the
  tildified path, its amount, a `Link` to the import's row and its own segments, so imports nest). Instructions
  files reach the session as written: `$ARGUMENTS` and !`command` are only filled in or run in a skill or command
  that runs, so they stay text. Fenced blocks are skipped; imports also skip code spans, as `scan::imports` does.
  A reference that is missing, repeated, circular or more than `MAX_IMPORT_HOPS` (4) deep stays text. The memory
  index stops after `MEMORY_INDEX_LINES` lines or `MEMORY_INDEX_BYTES` (25 KB, `scan::memory_head`) with a `note`
  on the lines left out. A listing's text is one line per item as the tool lists it: `- name: description` (a
  command with its `/`; a skill's or command's description cut at `MAX_LISTED_DESCRIPTION`, 1 536 characters).
- **Layers** (`layers`): every source with an item that loads and every plugin that is turned off, in source
  order (never reordered by the switches), with what its items add every session when on, `on`, `turnedOff`,
  `switched` (differs from how the environment has it) and the `hint` a click follows. `lead` is the page's lead
  text.
- **Totals**: `tokens` and `total` of the preview, `actualTokens` of the environment as it is, and while a layer
  is switched `change` (`≈ 18k → 12k`) and `delta` (`−6k`, `+33`); `windows` and `warning` of the preview.

### The switches (`switches.rs`, `commands.rs`)

`PreviewState` in `AppState` holds the switches and the layers the last resolve saw; it is the one state the view,
the Preview menu and the palette share, transient and never saved. Its transitions take the resolved `Environment`
and return whether the switches changed: `include(key)` (refused with `not_found` for a key no layer has),
`reset` and `follow` (after an environment change); each prunes the switches and keeps the new layers.
`PreviewSwitches::toggle(key, layers)` puts a plugin that is turned off into `on` and any other source into `off`
(a second toggle takes it out); `keep_only` drops switches no layer can show. Every change runs on the bus:

| Command | Does |
|---|---|
| `preview:include:<source key>` | Flips the source in the preview (hidden family; `not_found` for a key no layer has) |
| `preview:reset` | Reset Preview: back to the environment as it is; on while something is switched |

Both resolve the open environment, run the `PreviewState` transition, emit `preview_changed` when the switches
changed, refresh the menu bar and show the sources in the Preview menu (`menu::show_preview_sources`).
After every `environment_changed` (and at startup) `follow_environment` runs `follow`, so the menu lists the new
environment's sources and stale switches go.

## Commands

| Tauri command | Does |
|---|---|
| `get_overview` | The open environment's `Overview` |
| `session_preview` | The `SessionPreview` with the switches applied |
| `preview_switches` | The `PreviewSwitches` |

Both run on a blocking thread (`environment::commands::with_scan`, `with_resolve_context`).

## The page

- `queries/useOverview.ts`: `useOverview`, `useSessionPreview(enabled)` (keeps the last answer while the next
  loads) and `usePreviewSwitches`; `useEvents.ts` makes them stale on `environment_changed` and
  `settings_changed`, the preview's two also on `preview_changed`.
- `sidebar/CostSummary.tsx`: the context panel at the bottom of the sidebar: the donut (`Donut.tsx`, inline SVG,
  one dash of the ring per segment, a 2px gap between segments) centered above its full-width legend, a "?" whose
  tooltip is the `context-used` glossary text, the window bars (`WindowBars.tsx`) and the model line. The center
  shows `panel.percent` and its caption, or the focused category's amount and label, and opens Session Preview.
  Hovering a segment or a legend row focuses the category (its segment grows outward into room the ring leaves,
  the other segments, legend rows and bar parts fade); a click on either toggles `highlight` in the list store,
  which stays focused, and the list fades rows of other categories (`ListRow.category`; rows without one fade
  too). Colors are the `--chart-*` tokens (`lib/categories.tsx`).
- `overview/OverviewView.tsx`: the head ("Environment", the lead, the profile and project), the tiles Every
  session, When used and Items, the window meters (`WindowShares.tsx`), "Worth a look" with the problems
  (`InsightList.tsx`), By source and By type (`CostTable.tsx`: a row's name is a button that runs the list store's
  `showGroup(mode, key)`, which selects the group with no row so the detail shows its summary), the breakdown,
  whose categories unfold into their items (`Breakdown.tsx`), and the footnote;
  `links.tsx` turns a `Link` into a row that selects its list row (`useLinkRow`, `LinkRow`, `linkKey`). Both pages
  start with `detail/DetailHead.tsx`.
- `preview/SessionPreviewView.tsx`: the total with the window shares and the delta, the layer switches (state
  by color, a plugin that is turned off dashed; Reset Preview keeps its slot; a click runs `preview:include:<key>`
  or `preview:reset`) and the blocks, each with a fold chevron in a fixed slot and its text.
  `preview/BlockText.tsx` renders the segments: monospaced, wrapped, an imported file as a box headed by its link
  and amount, dynamic values outlined with their hint as the tooltip. `preview/state.ts` (`usePreview`) holds the
  folded blocks.
- `shell/EnvironmentTotal.tsx`: while `preview_switches` has a switch the status bar shows the preview's `change`
  and `delta` instead of the total and its `context` share; the warning tone (`--warning-text`) follows the shown
  total.
