# Commands, menus and Settings

How an action reaches its code ([ADR 0008](adr/0008-commands-live-in-rust.md)), how the menu bar and the palette list it
([ADR 0031](adr/0031-the-palette-runs-the-menus.md), [ADR 0032](adr/0032-the-menu-bar-is-updated-in-place.md)), how keys are bound ([ADR 0033](adr/0033-keyboard-first.md)) and how Settings is built
([ADR 0034](adr/0034-settings-is-its-own-window.md)).

## The bus

`src-tauri/src/bus/`: `CommandBus<H: Host>` holds commands (`Command::new(id, title)`, `.help`, `.hidden`,
`.enabled_when`, then `.run` or `.run_now`) and families (`.family("<arg>")`: the id is a prefix, the rest is
the argument). An exact id wins over a family, the longest family prefix over a shorter one. `start` refuses
unknown (`not_found`) and disabled (`invalid`) ids. `visible` lists the commands that aren't hidden (a family as
`<prefix><arg>`), for `claude-manager commands` ([cli.md](cli.md)). The app is the host (`bus::app`); `register` in
`bus/commands.rs` adds the app's own commands; a feature adds its own `register`.

| Id | Does |
|---|---|
| `app:settings` | Opens Settings where it was |
| `app:settings:<page>` | Opens Settings at a page or row id (hidden); Help → Keyboard Shortcuts… (⇧⌘K) runs `app:settings:shortcuts`, the profile pop-up's Manage Profiles… `app:settings:profiles` |
| `page:<id>` | Shows the main window and emits `page_command` with `<id>` (hidden) |
| `window:close` | Hides the window in front (hidden) |
| `app:logs`, `app:data` | Open Log Folder, Show Data Folder |
| `app:quit` | Quits |
| `project:open` | Open Project…: the folder panel, then opens the chosen project ([environment.md](environment.md)) |
| `project:close` | Close Project (File menu): back to the profile alone; on while a project is open |
| `project:select:<folder>` | A recent project in the open profile (hidden family; File → Open Recent) |
| `profile:select:<folder>` | A profile, keeping the open project (hidden family; File → Profile, the palette's "Switch to Profile <name>") |
| `environment:continueSwitch` | Opens the environment the three above waited with (hidden): with unsaved changes they keep it in `AppState::pending_switch` and run the page command `editor.confirmSwitch`, which asks, then runs this |
| `environment:reload` | Reload: scans the open environment again |
| `preview:include:<source>` | Puts a source into the session preview or leaves it out; a plugin that is turned off is turned on (hidden family, [overview.md](overview.md#the-switches-switchesrs-commandsrs)) |
| `preview:reset` | Reset Preview: the session preview as the environment is; on while something is switched |
| `claude:launch` | Launch Claude Code (⇧⌘L, File menu): opens the chosen terminal in the project, on the open profile; off while `claude` isn't found ([launch.md](launch.md)) |

Navigation is page commands too (`src/commands/navigationCommands.ts`, [navigation.md](navigation.md)): Go → Back
(⌘[) and Forward (⌘]), enabled while the history has a place that way, and Go to Item… (⌘P, the palette with `@`);
File → Switch Project… (⌃⌘P, the palette with `:`).

The list's actions are page commands with menu items: Go → Environment, Session Preview (⌘0, Sessions on Preview), Sources (⌘1),
Types (⌘2), Files (⌘3), the Source and Location submenus (below), then All Types (⌥⌘0, `page:go.type.all`) and each
type in the type table's order (⌥⌘1–9 from Context Files and Memory to Output Styles; Settings Files has no key;
`page:go.type.<type id>`); View → Focus Previous Pane (⌥⌘←) and Focus Next Pane (⌥⌘→) (`page:view.focusPane.previous`,
`.next`: the sidebar, the list and the detail in turn, wrapping; `focusPane` in `src/lib/focus.ts`); List → Find… (⌘F, the list's search),
Every Session Only (⌥⌘A), Sort by Cost. They live in `src/commands/listCommands.ts`, with
the page command families `go.source.<key>` and `go.location.<key>` (`LIST_FAMILIES`): a family is a prefix whose
rest Rust names (`registerFamilies` in `registry.ts`; `getCommand` resolves an exact id first).

The selected row's reading actions are page commands too, in the Item menu (`src/commands/itemCommands.ts`):
Outline, Show Source (⌥⌘U), Go to Winning Item (⌘J, `item.showWinner`: on while the selected row is a shadowed
item's), Next Issue (⌘', `item.nextIssue`: on while the shown item has issues, [reading.md](reading.md#next-issue)),
Reveal in Finder (⌥⌘R), Copy Path (⌥⌘C). Their `when` checks the selected row (a winner for Go to Winning
Item, issues for Next Issue, a path for the last two), so they neither run nor show in the palette without one; a row's right-click menu offers
them in the page ([reading.md](reading.md)).

The file operations are page commands too (`src/commands/operationCommands.ts`,
[file-operations.md](file-operations.md)): File → New Item… (⌘N) and New File… (⌥⌘N, in Files mode with a row that
has a path); Item → Duplicate (⌘D), Move…, Rename… (with an item or file row selected), Convert to Skill (a
command row) and Remove… (a row Rust marks `removable`; no key, so ⌘⌫ keeps deleting text in fields), Uninstall Plugin… (a plugin's item row; a plugin's sidebar group also offers it on right-click). Rust says why one can't be done when it runs (a toast); a row's right-click menu offers them below
its reading actions, and a folder row's offers New File….

Editing is page commands in the Item menu too (`src/commands/editCommands.ts`, [editing.md](editing.md)): Edit
(⌘E; ↵ in the list runs it too while the selected row's detail says it can be edited, `useListKeys`), Save (⌘S) and Show Changes (⇧⌘D). Show History… (`src/commands/historyCommands.ts`, [history.md](history.md))
follows them, on while a file's row is selected and not edited. Three page commands without menu items answer Rust when the window closes,
Open Project… runs or the environment switches (Open Recent, Close Project, Profile) while the page has unsaved
changes: `editor.confirmClose`, `editor.confirmOpenProject`, `editor.confirmSwitch`.

The page runs a bus command with `api.runCommand(id)` (`run_command`); menu clicks spawn it (`menu::clicked`).

## The menu bar

`src-tauri/src/menu/items.rs` holds `MENUS`: each menu's title and its groups of `Item { label, command,
accelerator }`, in menu bar order (App, File, Edit, View, Go, List, Preview, Item, Window, Help); `build.rs` builds the bar from
it, with macOS's standard items (About, Services, Hide, the editing items, Minimize, Enter Full Screen) around them.
File → Open Recent (after Switch Project…, at most `RECENT_LIMIT` recent projects, the open one checked), File →
Profile (after Close Project, in a group of its own, every profile with the open one checked), Go → Source and
Location (after Files, in a group of their own: the sidebar's groups of Sources and Files mode,
`page:go.source.<key>` / `page:go.location.<key>`) are `menu/lists.rs`'s `LISTS`: each a submenu after a fixed
item, built from `MenuLists` (managed state) and kept in place by `lists::show` (the same commands only take new
labels and checks, other entries replace them; an empty list shows a disabled line; the change is queued on the
main thread with no lock held, since a menu call from another thread waits for it). `menu/follow.rs`
`follow_environment` computes their entries after every environment change (`lifecycle::announce`, `start`) and
profile change, then refreshes the enabled states; sources read from a scan of an environment that is no longer open
are dropped (the session preview's switches do the same, `preview::commands::switch`).
Preview is built with an id (`menu/preview.rs`): a disabled caption, one check item "Include <source>"
(`preview:include:<key>`) per layer of the session preview, checked while it is in the preview, then Reset Preview.
`show_preview_sources` keeps them in place after a switch or an environment change: the same sources only change
their checks, other sources replace them, on the main thread like `lists::show`. Their state is `AppState::preview`, never the page's.
Edit and Window hold standard items only; View holds the panes (Toggle Sidebar, Focus Previous / Next Pane), Reload
and the palette. Only items of known commands show; the bus decides enabled states. Every key needs ⌘ or ⌃.

`menu::install` builds the bar once. `menu::refresh` compares the keys and pause state the bar was built with:
the same → each item's enabled state is set in place; different → the bar is built again. Settings changes and
`pause_menu_keys` (while Settings → Shortcuts records a key) call it.

The status bar's key hints (`menu/hints.rs`, `status_hints`) are Go to Item…, Find…, Command Palette… and Keyboard
Shortcuts… with their effective keys (labels Go to, Search, Commands, Shortcuts); a hint whose key was removed is
left out, and `settings_changed` makes them stale.

Keys are stored in the page's notation (`Mod+Shift+K`); `keys::Combo` parses both that and Tauri's
(`CmdOrCtrl+Shift+K`). `effective_accelerator` applies the owner's override, falling back to the default when a
menu can't take it.

## Page keys

`src/commands/registry.ts` holds each window's page commands (`id`, `title`, optional `defaultBinding` and
`when`). `useShortcuts` routes keydowns (bare keys never fire in text fields); `useShortcutOverrides` applies the
settings' `shortcuts`. A menu item `page:<id>` runs the main window's command `<id>` through `page_command`; such
commands carry no binding of their own, since the menu item holds the key. While a sheet, the palette or a menu is
open (`layerIsOpen`) a `page_command` runs nothing, so a menu key never reaches the window behind it; only Rust's
questions about unsaved changes (`ASKS_OVER_LAYERS` in `editCommands.ts`) still ask (`commands/index.ts`).

## The palette

`src/palette/`: `api.menuCommands()` lists the enabled menu items with their current keys (Command Palette…
left out), the menus' lists' entries that have a palette label where their submenu is (`with_lists`: "Switch to
Profile <name>" checked for the open one, "Go to Source <name>", "Go to Plugin <name>" for a plugin, "Go to Location
<name>"; Open Recent's projects stay the `:` rows) and the Preview menu's "Include <source>" items with `checked`
(`with_preview_sources`; a plugin that is off is included this way); a `page:` item runs the page command directly, any other runs on the bus. Settings pages follow as
`Settings: <page>`, found by their rows' titles too. Prefixes (`prefixes.ts`): `>` the menu commands, `@` Go To's
items (`api.goToItems()`, recently opened first under Recently Opened), `:` the recent projects with the open one
checked, No Project and Open Project. Without a prefix a query also finds items (at most `MIXED_ITEM_LIMIT`) and
recent projects below the commands (`sections.ts`). `openPalette(text)` opens it with a prefix typed. Ranking is `lib/rank.ts`: label starts with → a word starts
with → every word → letters in order.

## Settings

The window (`window/settings.rs` on Burrow's `SettingsWindow`, label `settings`) is built on first use, hidden on close, and opened at a page
through `?page=` or the `open_settings` event. Pages register in `src/registry/settingsPages.ts` with their
`rows` (id = the row's `anchor`); the search ranks pages and rows, a row hit opens its page scrolled to the row
with a wash. Changes go to Rust at once (`set_appearance`, `set_shortcut`, `reassign_shortcut`,
`reset_shortcut`, `set_core_tokens`), which emits `settings_changed`; `queries/useEvents.ts` makes the reads stale. Settings are held
in memory (`store::settings::SettingsStore`) until `JsonStore` backs them.

To add a page: a component with its `ROWS`, registered in `src/settings/pages.ts`; every row's `anchor` matches
an entry in `rows`.
