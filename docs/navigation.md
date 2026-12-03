# Navigation

Getting around the main window: Back and Forward, Go To and the project switcher in the palette
([ADR 0031](adr/0031-the-palette-runs-the-menus.md)), and the glossary in the labels' tooltips
([ADR 0029](adr/0029-one-tooltip-host-per-window.md)).

## Back and forward (`src/navigation/`)

The history is view state, so it lives in the page, one per window ([ADR 0001](adr/0001-rust-owns-the-logic.md) leaves view state
to the page). A `Place` is the mode, the sidebar selection and the selected row.

- The history itself is Burrow's (`visit`, `stepBack`, `stepForward`, `emptyHistory`, `History<P>`); `travel.ts`
  gives it the app's place and rules: `visitPlace(history, place, now)` puts the current place on `back` and drops
  `forward`; a move within `SETTLE_MS` of the last one that keeps the mode and the sidebar group replaces the
  current place instead (↑↓ through the list is one step); `back` keeps at most `MAX_BACK`. `useHistory` holds it.
- `travel.ts`: `goBack` / `goForward` set the history first, then the list (`useList`), so recording the move
  changes nothing. `goToPlace` / `goToItem` are Go To; `goToItem` takes a `RowTarget` (id, places, every session) and
  an optional mode, so `claude-manager item` and `file` select through it too (`LaunchEvent::Select`, [cli.md](cli.md)).
- The detail's links go through `goToItem` too: a shadowed item's winner (its state note and Go to Winning Item,
  ⌘J) and a skill's files (`goToItem(target, "files")`, which opens Files mode on the location's group); each is
  one step back.
- `useNavigationSync.ts` (mounted in `App.tsx`) records every list change once `ui.json` is restored, tells Rust
  which item stayed selected for 500 ms (`note_item_opened`) and starts a fresh history when another profile or
  project opens (`environment_changed` with `selection`).

Commands (`src/commands/navigationCommands.ts`): `history.back` (Go → Back, ⌘[), `history.forward` (Go → Forward,
⌘]), each enabled while there is a place that way; the toolbar's chevrons turn off rather than go away.

## Go To and the project switcher

`palette.goTo` (Go → Go to Item…, ⌘P) opens the palette with `@`, `palette.projects` (File → Switch Project…,
⌃⌘P) with `:` (`openPalette(text)` in `state/store.ts`).

- **Items**: Rust's `go_to_items` (`src-tauri/src/navigation/go_to.rs`, `items_for`) lists every item of the open
  environment as a `GoToItem` (name, slug unless it repeats the name, `Skill · User`, icon, `places`, whether it
  loads every session, whether it was opened recently): the ids in `recent-items.json` for this environment first,
  in that order, then the rest by name. The palette ranks with Burrow's `ranked`, ties keep Rust's order, so recent
  items stay first. Choosing one keeps the mode (Files mode falls back to Sources for a connector, which has no
  file), selects the group that holds it when a group was selected, clears the search and turns Every Session Only
  off when it would hide the item.
- **Recently opened** (`store/recent_items.rs`, `recent-items.json`): per environment (profile + project) the last
  `MAX_ITEMS` item ids, the environment used last first, at most `MAX_ENVIRONMENTS`; blank ids are not stored
  and environments without items are dropped. Rust keeps it rather than the
  page so the order survives a restart and Rust does the ranking.
- **Projects**: the recent projects (`recent_projects`) with the open one checked, then No Project and Open
  Project (the `project:open` bus command). Choosing one calls `select_project`. `projectChoices` (`goTo.ts`)
  builds them once for the palette's `:` rows and the toolbar's project pop-up.

## Glossary

`src-tauri/src/navigation/glossary.rs` holds `GLOSSARY`: each term's `key`, the word as labels show it and a
short explanation; `glossary` hands it to the page, `useGlossary()` (`src/queries/useNavigation.ts`) looks a key up.
Keys: plain terms (`environment`, `session-preview`, `every-session`, `when-used`, `estimate`, `core`,
`context-used`, `context-window`, `model`, `shadowed`, `needs-approval`, `import`, `output-style`), sources (`source:<source key>`,
every plugin as `source:plugin`; `navigation/glossary.ts` `groupTerm`) and properties (`property:paths`).
A label shows its term in `title`, after what it already says (`tooltip(...)`).

| Tauri command | Does |
|---|---|
| `go_to_items` | Every item of the open environment for Go To, recently opened first |
| `note_item_opened(id)` | Puts the item first in the open environment's recent items |
| `glossary` | Every term with its explanation |
