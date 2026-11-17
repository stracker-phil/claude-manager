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
| `everySession`, `whenUsed` | the totals as the app shows them (`≈ 18k`) |
| `windows` | the every-session total as a share of each context window (`Totals::windows`) |
| `model` | the `model` setting that wins, or `DEFAULT_MODEL` |
| `warning` | the total is above `cost::WARNING_TOKENS` (half the 200k window) |
| `insights` | "Worth a look" (below) |
| `breakdown` | each category with every-session tokens, in list order: tokens, `amount`, `percent` of the total and its items (most expensive first, ties by name); the core has a `note` instead |
| `donut` | the same categories as arcs: `start` and `sweep` as fractions of the circle, clockwise from the top |
| `panel` | the sidebar's context panel (`overview/panel.rs`): `percent` of the primary window (`cost::primary_window`: 1M for a `[1m]` model, else 200k) with its `caption` ("before you type"), one `WindowBar` per window (primary first: "200k context", "8.3% used", a share of the window per category) and `modelLine` ("Model setting: opus", "Model setting: default") |

A `Link` is a row the overview or the preview points to: a label, a muted detail (the source) and the row's
`Places`. The page selects `places.item` in Sources and Types mode and `places.file` in Files mode while the list
shows that row; otherwise the link is off.

## Worth a look (`overview/insights.rs`, `imports.rs`)

`insights(&Environment, &InsightContext)` lists attention first, then info, then fine; within a tone in the order
below. Each insight has a stable `key`, its `kind`, `tone`, `text` and the `links` it is about (at most five).

| Kind | Tone | When |
|---|---|---|
| `overWarning` | attention | the every-session total is above `WARNING_TOKENS` |
| `problem` | attention | one per scan problem (unparsable file, broken import, `claude mcp list` failed), the first `MAX_PROBLEMS`, the last naming how many more; linked to the item it belongs to, else to its file (a Files mode row) |
| `largestFile` | attention | the CLAUDE.md file, rule, memory index or output style that loads the most every session, from `LARGE_FILE_TOKENS` (2 000) on |
| `descriptions` | attention / fine | per type (skills, agents, commands) that loads: the items whose description is longer than `LONG_DESCRIPTION_CHARS` (500), longest first; or that all are short enough, the longest named |
| `duplicate` | info | per item that shadows others: how many places define it and which source wins; linked to the winner and the losers |
| `heavyImport` | info | the `MAX_HEAVY_IMPORTS` (2) heaviest loaded imports of files that load every session, from `HEAVY_IMPORT_TOKENS` (500) on, counted with what they import; linked to the import's row |
| `staleMemory` | info | memory notes unchanged for more than `STALE_AFTER_DAYS` (60), oldest first |
| `contextHooks` | info | "N hooks add their output to every session": active hooks on context events (`list::adds_output`), whose output isn't in the estimate |

## The session preview (`preview/`)

`preview::build(&Scan, &ResolveContext, off, home) -> SessionPreview`. `off` holds source keys (`user`,
`plugin:<id>`); the scan is resolved again without their items, so a same-named item of another source can win
instead and the settings that remain decide the model, the output style and MCP approvals. Nothing is written.

- **Blocks** (`blocks.rs`), in session order: Claude Code core, the CLAUDE.md files that load every session (in
  source order) with their loaded imports as lines, rules without `paths`, the memory index, Skills (skills and
  commands), Agents and MCP tools as one listing each (one line per item), the output style. Each block has its
  category, tokens and `amount`; a file's block links to its item, a listing's lines to theirs.
- **Layers**: every source with an item that loads, in source order, with what its items add every session
  with every layer on and whether it is `on`. A layer that is off stays in the list.
- **Totals**: `tokens` and `total` of the preview, `actualTokens` with every layer on, and while a layer is off
  `change` (`≈ 18k → 12k`) and `delta` (`−6k`); `windows` and `warning` of the preview.

## Commands

| Tauri command | Does |
|---|---|
| `get_overview` | The open environment's `Overview` |
| `session_preview(off)` | The `SessionPreview` with the sources keyed in `off` switched off |

Both run on a blocking thread (`environment::commands::with_scan`, `with_resolve_context`).

## The page

- `queries/useOverview.ts`: `useOverview` and `useSessionPreview(off)` (keeps the last answer while the next
  loads); `useEvents.ts` makes both stale on `environment_changed` and `settings_changed`.
- `sidebar/CostSummary.tsx`: the context panel at the bottom of the sidebar: the donut (`Donut.tsx`, inline SVG,
  one dash of the ring per segment, a 2px gap between segments) centered above its full-width legend, a "?" whose
  tooltip is the `context-used` glossary text, the window bars (`WindowBars.tsx`) and the model line. The center
  shows `panel.percent` and its caption, or the focused category's amount and label, and opens Session Preview.
  Hovering a segment or a legend row focuses the category (its segment grows outward into room the ring leaves,
  the other segments, legend rows and bar parts fade); a click on either toggles `highlight` in the list store,
  which stays focused, and the list fades rows of other categories (`ListRow.category`; rows without one fade
  too). Colors are the `--chart-*` tokens (`lib/categories.tsx`).
- `overview/OverviewView.tsx`: the totals, the model, the window meters (`WindowShares.tsx`), "Worth a look"
  (`InsightList.tsx`) and the breakdown, whose categories unfold into their items (`Breakdown.tsx`);
  `links.tsx` turns a `Link` into a row that selects its list row (`useLinkRow`, `LinkRow`, `linkKey`). Both pages
  start with `detail/DetailHead.tsx`.
- `preview/SessionPreviewView.tsx`: the total with the window shares and the delta, the layer switches (state
  by color; Turn All On keeps its slot) and the blocks. `preview/state.ts` (`usePreview`) holds the layers that are
  off for the app's lifetime; nothing is saved.
- `shell/EnvironmentTotal.tsx`: while a layer is off the status bar shows the preview's `change` and `delta`
  instead of the total and its `context` share; the warning tone (`--warning-text`) follows the shown total.
