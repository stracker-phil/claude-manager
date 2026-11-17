# Reading an item

The detail pane shows what the selected list row is: an item's title, lead, property table, body, imports,
readable configuration and raw source, or a file's text. Rust builds all of it (`src-tauri/src/detail/`); the
page renders it (`src/detail/`).

## The detail (`detail/mod.rs`)

`for_row(&DetailContext, id) -> ItemDetail` takes a list row id: an item id, `file:<path>` or
`import:<parent row>:<path>`; a row the open environment doesn't have is `not_found`. `DetailContext` is the
`ClaudePaths`, the selection, the resolved environment and its scan (`environment::commands::with_scan`, on a
blocking thread).

| Field | Holds |
|---|---|
| `title`, `kindLabel`, `sourceLabel`, `slug`, `icon` | the human name, the type's label (or `File`), the source, the slug unless it repeats the name |
| `lead` | the description, for Markdown items only (settings, hooks and servers describe themselves in their rows) |
| `notice`, `stateNote` | what Claude Code does with it (commands merge into skills), why it doesn't load (`list::state_reason`), or that nothing loads a file |
| `properties` | the frontmatter in schema order with the schema's labels, `name` and `description` and empty values left out; csv and list fields as lists; then a rule's globs, a skill's other files, a memory note's date |
| `cost` | every session and when used (`≈ 120`), and whether it counts in this environment |
| `body`, `outline` | the Markdown body as blocks and its top-level headings |
| `groups` | readable settings, an MCP server's or a hook's entry (below) |
| `imports` | a CLAUDE.md file's, rule's or memory note's imports depth first, with the row ids the list gives them (`import:` in Sources and Types mode, `file:` in Files mode), the problem and the cost |
| `source` | the raw file (Markdown items, settings files) or a hook's or server's JSON entry, for Show Source |
| `path`, `displayPath`, `readOnly` | the file, with `~`, and whether the app may write it |

A file row stands for its item (a settings file for itself, not its hooks; a file with one item for that item);
a file of several items (`.mcp.json`, `.claude.json`) and a file no item stands for show the file itself.
`file.rs` reads only files the environment knows (an item's file or extra file, an import, a file of a Files
mode location), up to `MAX_SHOWN_BYTES`; Markdown renders, anything else is one code block. A known file that is
gone says so in its notice; a broken import's state note (`Missing`) stands alone.

## Markdown (`detail/markdown.rs`, `blocks.rs`)

`parse(text) -> Vec<Block>` uses `pulldown-cmark` with tables, strike-through and task lists
([ADR 0018](adr/0018-outside-content-is-rendered-from-structured-data.md)). Blocks: headings
(with an id unique in the document: `slugify`, and when that id is taken the first free `-2`, `-3`, …),
paragraphs, lists (ordered with their start,
task items with their box), code with its language, quotes, tables with alignment, rules, and HTML blocks as
text. Inlines: text, code, emphasis, strong, strike-through, links (`external` only for https; the page opens
those through `open_url` and shows the target of any other), images as their alt text and path (never loaded),
line breaks. Inline HTML stays text; a YAML frontmatter block is left out.

## Readable configuration (`settings.rs`, `config.rs`, `properties.rs`)

`Property { key, label, value }` with `PropertyValue` text, code (machine text), list (`code` for tools and
rules) or pairs. A settings file reads as General (model, output style, …), Permissions (allow, ask, deny,
default mode, more folders), Environment, Hooks (one row per event: `matcher → command`), Plugins (on, off),
MCP servers, then Other with every key not shown above. An MCP server reads as its transport, command and
arguments or URL, variables and headers, and the status `claude mcp list` reported; a hook as its event and
matcher, then each command or prompt with its timeout. Values of environment variables and headers whose name
contains `key`, `token`, `secret`, `password`, `passwd`, `credential`, `auth`, `cookie` or `session` show as
`MASK` (`••••••`); Show Source shows the file as it is.

## Commands

| Tauri command | Does |
|---|---|
| `item_detail(id)` | The row's `ItemDetail` |
| `reveal_in_finder(id)` | Shows the row's file or folder in Finder (`row_path`: only an item's file, a location's file, or a folder at or below a location's root that holds its files) |

The Item menu holds the reading actions as page commands (`src/commands/itemCommands.ts`), enabled while a row
with a path (Reveal in Finder ⌥⌘R, Copy Path ⌥⌘C) or any item or file row (Outline, Show Source ⌥⌘U) is
selected; the palette lists them only then. Copy Path writes the row's `path` to the clipboard. Reveal in Finder
and Copy Path are defined once (`PATH_ACTIONS` in `src/detail/actions.ts`) for the Item menu and a row's
right-click menu; the Outline command counts up `outlineRequest`, and the detail strip opens the Outline under
its button.

## The page (`src/detail/`)

- `DetailPane.tsx`: the shown row's detail (`useItemDetail`, which keeps the last detail while the next loads),
  or the empty state (a `not_found` error says the row is no longer in the environment, any other shows its
  message); an import's click selects its row while the list shows one (sorted by cost it shows none, and the
  import's button is off).
- `DetailStrip.tsx`: Outline (a menu of the headings, indented by level; choosing one unfolds what hides it and
  scrolls to it), Show Source (a toggle, state by color), Show History (the file's history,
  [history.md](history.md)) and Reveal in Finder; each keeps its slot and turns off when it doesn't apply.
- `ItemDetailView.tsx`, `DetailHeader.tsx`, `PropertyTable.tsx`, `ImportList.tsx`: the head, the tables and the
  imports; `MarkdownView.tsx` and `Inlines.tsx` render the blocks; top-level headings fold what is below them up to
  the next heading of their level (`folding.ts`), the chevron in the gutter on hover.
- `state.ts` (`useDetail`): folded headings per row, Show Source, the heading to scroll to.
- `actions.ts`: Reveal in Finder, Copy Path, the Outline, and a row's right-click menu (Show Source, Reveal in
  Finder, Copy Path; a folder's: the last two), drawn in the page by `components/menu/`
  ([ADR 0030](adr/0030-menus-are-drawn-in-the-page.md)).

`queries/useEvents.ts` makes the detail stale on `environment_changed` and `settings_changed`.
