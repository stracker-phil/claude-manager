# Commands, menus and Settings

How an action reaches its code ([ADR 0008](adr/0008-commands-live-in-rust.md)), how the menu bar and the palette list it
([ADR 0031](adr/0031-the-palette-runs-the-menus.md), [ADR 0032](adr/0032-the-menu-bar-is-updated-in-place.md)), how keys are bound ([ADR 0033](adr/0033-keyboard-first.md)) and how Settings is built
([ADR 0034](adr/0034-settings-is-its-own-window.md)).

## The bus

`src-tauri/src/bus/`: the app's `Bus` is Burrow's `CommandBus<AppHandle, AppError>` (`bus::app`, made by `bus::new`,
whose report logs a failed menu command's kind). It holds commands (`Spec::new(id, title)`, `.help`, `.hidden`,
`.enabled_when`, then `.run` or `.run_now`) and families (`.family("<arg>")`: the id is a prefix, the rest is
the argument). An exact id wins over a family, the longest family prefix over a shorter one. `start` refuses
unknown (`not_found`) and disabled (`invalid`) ids (`From<BusError> for AppError`). `list` gives every command with
its state; `claude-manager commands` shows those that aren't hidden (a family as `<prefix><arg>`, [cli.md](cli.md)).
`register` in `bus/commands.rs` adds the app's own commands; a feature adds its own `register`.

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
rest Rust names (`registerFamilies` in `registry.ts`; `commandOf` resolves an exact id first).

What can be done to one list row is declared once (`src/commands/rowCommands.ts`, Burrow's `itemCommands`): the Item
menu's page commands run it on the selected row, a row's right-click menu (`src/list/rowMenu.ts`) on the clicked one,
with the command's title and key. `itemCommands.ts` adds New Item…, Outline and Next Issue.

The reading actions in the Item menu:
Outline, Show Source (⌥⌘U), Go to Winning Item (⌘J, `item.showWinner`: on while the selected row is a shadowed
item's), Next Issue (⌘', `item.nextIssue`: on while the shown item has issues, [reading.md](reading.md#next-issue)),
Reveal in Finder (⌥⌘R), Copy Path (⌥⌘C). Their `when` checks the selected row (a winner for Go to Winning
Item, issues for Next Issue, a path for the last two), so they neither run nor show in the palette without one; a row's right-click menu offers
them in the page ([reading.md](reading.md)).

The file operations ([file-operations.md](file-operations.md)): File → New Item… (⌘N) and New File… (⌥⌘N, in Files mode with a row that
has a path); Item → Duplicate (⌘D), Move…, Rename… (with an item or file row selected), Convert to Skill (a
command row) and Remove… (a row Rust marks `removable`; no key, so ⌘⌫ keeps deleting text in fields), Uninstall Plugin… (a plugin's item row; a plugin's sidebar group also offers it on right-click). Rust says why one can't be done when it runs (a toast); a row's right-click menu offers them below
its reading actions, and a folder row's offers New File….

Editing is page commands in the Item menu too (`src/commands/editCommands.ts`, [editing.md](editing.md)): Edit
(⌘E; ↵ in the list runs it too while the selected row's detail says it can be edited, Burrow's `useListKeys` in `ItemList.tsx`), Save (⌘S) and Show Changes (⇧⌘D). Show History… (`src/commands/historyCommands.ts`, [history.md](history.md))
follows them, on while a file's row is selected and not edited. Three page commands without menu items answer Rust when the window closes,
Open Project… runs or the environment switches (Open Recent, Close Project, Profile) while the page has unsaved
changes: `editor.confirmClose`, `editor.confirmOpenProject`, `editor.confirmSwitch`.

The page runs a bus command with `api.runCommand(id)` (`run_command`); menu clicks spawn it (`menu::clicked`).

## The menu bar

`src-tauri/src/menu/items.rs` holds `MENUS`: each menu's title and its groups of `Item { label, command,
accelerator }`, in menu bar order (App, File, Edit, View, Go, List, Preview, Item, Window, Help); `bar.rs` turns it into
Burrow's menu table (`menus` → `Vec<MenuSpec>`), with macOS's standard items (About, Services, Hide, the editing items, Minimize, Enter Full Screen) around them.
File → Open Recent (after Switch Project…, at most `RECENT_LIMIT` recent projects, the open one checked), File →
Profile (after Close Project, in a group of its own, every profile with the open one checked), Go → Source and
Location (after Files, in a group of their own: the sidebar's groups of Sources and Files mode,
`page:go.source.<key>` / `page:go.location.<key>`) are `menu/lists.rs`'s `LISTS`: each a submenu after a fixed
item (`lists::submenu`: a `Submenu` with the list's id, its entries without keys, an empty list showing a disabled
line), from `MenuLists` (managed state). `menu/follow.rs` `follow_environment` keeps their entries after every
environment change (`lifecycle::announce`, `start`) and profile change and refreshes the bar; sources read from a scan of an environment that is no longer open
are dropped (the session preview's switches do the same, `preview::commands::switch`).
The Preview menu (`menu/preview.rs`) starts with a disabled caption and one check item "Include <source>"
(`preview:include:<key>`, no key) per layer of the session preview, checked while it is in the preview, then Reset
Preview. They sit in the menu itself, not in a submenu, so new checks are set in place but another set of sources
builds the bar again. Their state is `AppState::preview`, never the page's.
Edit and Window hold standard items only; View holds the panes (Toggle Sidebar, Focus Previous / Next Pane), Reload
and the palette. Only items of known commands show; the bus decides enabled states. Every key needs ⌘ or ⌃ (a bare
function key passes too).

`menu::refresh` plans the bar (`plan_now`: the table, the bus, the owner's keys, the lists and the preview's sources,
through Burrow's `MenuBar::plan`, which reads the owner's keys itself, `menu::manage`) and shows the plan through Burrow's `MenuBar` (managed state) on the main thread: only
states changed → set item by item; a list's entries changed → refilled inside its submenu, also while the menu is
open; anything else → the bar is built again. It runs at startup, after settings changes, environment and preview
changes, and from `pause_menu_keys` (while Settings → Shortcuts records a key: no accelerators, and macOS's own
items are left out). A click on a check item keeps the mark the plan gave it (`MenuBar::clicked`).

The status bar's key hints (`menu/hints.rs`, `status_hints`) are Go to Item…, Find…, Command Palette… and Keyboard
Shortcuts… with their effective keys (labels Go to, Search, Commands, Shortcuts); a hint whose key was removed is
left out, and `settings_changed` makes them stale.

Keys are stored in the page's notation (`Mod+Shift+K`); `burrow_core::keys` parses both that and Tauri's
(`CmdOrCtrl+Shift+K`). The owner's override always wins over the item's default; one a menu can't carry shows after
the label. One command saves a change, `edit_shortcut`: it takes the page's `ShortcutEdit` as Burrow's `KeyEdit` (set,
clear or reset, with the holders the owner agreed to take the key from) and stores it in one save, normalized; a menu
item's key equal to its default drops the override. It refuses a key a menu item can't carry (`shortcuts::check` with
`Plan::check_key`). A window that loses the focus or closes while it records a key brings the menu's keys back
(`menu::wake_keys_on`). Settings → Shortcuts lists `Plan::shortcuts`.

## Page keys

Page commands (`id`, `title`, optional `defaultBinding` and `when`) live in Burrow's page-command registry
(`@burrow/ui`): `src/commands/index.ts` registers each window's commands (`registerPageCommands`) and installs
Burrow's key routing (`installPageKeys`; bare keys never fire in text fields); `useShortcutOverrides` hands the
settings' `shortcuts` to it (`setBindingOverrides`). A menu item `page:<id>` runs the main window's command `<id>`
through `page_command` and `runMenuCommand` (`registry.ts`); such commands carry no binding of their own, since
the menu item holds the key. While a sheet, the palette or a menu is open (Burrow's `overlayTakesKeys`) a
`page_command` runs nothing, so a menu key never reaches the window behind it: `runMenuCommand` calls
`runPageCommand` without `fromMenuBar` ([ADR 0049](adr/0049-shared-code-comes-from-burrow.md)). Only Rust's
questions about unsaved changes (the `aboveOverlays` commands in `editCommands.ts`) still ask.

## The palette

`src/palette/`: `api.menuCommands()` lists the enabled menu items with their current keys (Command Palette…
left out; the planned bar's items, `palette::listed`), the menus' lists' entries that have a palette label where their submenu is ("Switch to
Profile <name>" checked for the open one, "Go to Source <name>", "Go to Plugin <name>" for a plugin, "Go to Location
<name>"; Open Recent's projects stay the `:` rows) and the Preview menu's "Include <source>" items with `checked`
(a plugin that is off is included this way); a `page:` item runs the page command directly, any other runs on the bus. Settings pages follow as
`Settings: <page>`, found by their rows' titles too. Prefixes (`prefixes.ts`): `>` the menu commands, `@` Go To's
items (`api.goToItems()`, recently opened first under Recently Opened), `:` the recent projects with the open one
checked, No Project and Open Project. Without a prefix a query also finds items (at most `MIXED_ITEM_LIMIT`) and
recent projects below the commands (`sections.ts`). `openPalette(text)` opens it with a prefix typed. Ranking is Burrow's `ranked`: label starts with → a word starts
with → every word → letters in order.

## Settings

The window (`window/settings.rs` on Burrow's `SettingsWindow`, label `settings`; the page is Burrow's
`SettingsWindow` in `src/windows/settings/SettingsApp.tsx`) is built on first use, hidden on close, and opened at a page
through `?page=` or the `open_settings` event. Pages register in `src/registry/settingsPages.ts` with their
`rows` (id = the row's `anchor`); the search ranks pages and rows, a row hit opens its page scrolled to the row
with a wash. Changes go to Rust at once (`set_appearance`, `edit_shortcut`,
`set_core_tokens`), which emits `settings_changed`; `queries/useEvents.ts` makes the reads stale. Settings are held by
`store::settings::SettingsStore` on Burrow's `JsonStore` (`settings.json`; `keybindings.json` through `KeybindingsStore`).

To add a page: a component with its `ROWS`, registered in `src/settings/pages.tsx`; every row's `anchor` matches
an entry in `rows`.
