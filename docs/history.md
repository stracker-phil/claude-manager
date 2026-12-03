# History and revert

Every plan Claude Manager applies keeps the content it replaced, a file's history lists the changes that touched
it, and Revert plans the inverse of a change, reviewed and applied like any other plan
([ADR 0015](adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)). Rust: `src-tauri/src/history/`; the page:
`src/history/`.

## Recording (`history::apply_recorded`)

`apply_plan`, `apply_operation` and `apply_removal` all apply through `history::apply_recorded`:

1. `Snapshot::take(plan.changes())` (`snapshot.rs`) reads, before anything is written, the bytes of every file the
   plan writes over, removes or moves, and keeps them only when they still match the `Fingerprint` the plan was
   made from (applying it would conflict otherwise). It notes the permission bits of files removed or moved and the
   folders the plan will make for new files. A `Trash` is recorded as a `delete` of each file it moves, so Revert
   restores them from the history even after the Trash is emptied ([ADR 0047](adr/0047-removed-items-go-to-the-trash.md)).
2. `Plan::apply` writes through `FileWriter` as before; a refused or failed apply records nothing.
3. `History::record` keeps the entry and announces `history_changed`. When recording fails the plan stays applied:
   the failure is logged and `history_failed` carries the message to the page, which shows it as a toast.

An entry (`entry.rs`, `Entry`) holds its id, the time (UTC milliseconds), the plan's summary, the open profile and
project, the folders it made (`madeFolders`) and per change a `FileRecord`: the kind (`write`, `create`, `delete`,
`copy`, `rename`, `removeDir`, `restore`), the path (the target of a copy, rename or restore), the source (`from`),
the hash of the content before (writes, deletes, renames) and after (what it left at the path), and the mode of a
removed or moved file. Hashes are SHA-256 (`ContentHash`): unlike `Fingerprint`, they stay the same across runs and
builds, since the history outlives the app.

## On disk (`store.rs`)

JSON and plain files, no database ([ADR 0012](adr/0012-json-files-only-no-database.md)), in the app data folder
(the debug build's own, [ADR 0022](adr/0022-the-debug-build-is-a-separate-app-on-demo-data.md)):

```
<config dir>/history/                 0700
  <UTC ms, 13 digits>-<8 hex>/        0700, one per applied plan
    entry.json                        0600
    <index>.before                    0600, the content change <index> replaced
```

An entry is written into `.tmp-<id>/` (each file synced) and renamed into place, so it is complete or missing.
Unreadable entries are skipped (and logged). Pruning keeps at most `MAX_ENTRIES` (200) and drops entries older
than `MAX_AGE` (30 days); it runs when `AppState` opens and after each record, removes leftover `.tmp-` folders, and
never touches a folder whose name it doesn't recognize. `clear` drops every entry (Settings → Privacy & Data);
`claude-manager dev seed --yes` clears the debug build's history with the demo world.

## Revert (`revert.rs`)

`revert::plan(history, id, home)` undoes the whole entry, its changes in reverse order:

| The change | Revert |
|---|---|
| `write` | writes the content before back (a `Write` against the current content) |
| `create`, `copy`, `restore` | removes the file |
| `delete` | puts the file back with its bytes and mode (`FileChange::Restore` from `<index>.before`) |
| `rename` | moves it back |
| `removeDir` | nothing: the folder comes back with the files put back into it |

The folders the entry made are removed afterwards, deepest first, and only when empty. Each file must still hold
what the entry left there (its `after` hash); otherwise the revert is refused with `conflict` naming the file, so
nothing newer is lost. A file already as it was before is left out, so reverting twice plans nothing ("Nothing
changed", Apply off). The plan is held like any other and applied with `apply_plan`, which records the revert as
an entry of its own (reverting that redoes the change).

## Commands (`commands.rs`)

| Tauri command | Does |
|---|---|
| `file_history(path)` | `HistoryEntry[]` for the entries that touched the file (as target or source), newest first: id, `time`, `when` (`Nov 17, 2026, 14:05` in the Mac's region format and time zone, `time_format::date_time`, [ADR 0010](adr/0010-rust-formats-time-and-dates.md)), summary, what it did to this file (`change`: `Saved`, `Created`, `Moved here from ~/…`) and how many other files it touched |
| `history_changes(id, path)` | `FileDiff` of what the file held before the entry and what it holds now (empty before for a file the entry made) |
| `plan_revert(id)` | The revert's `PlanView`, held by id; `conflict` when a file changed since, `not_found` once the entry is gone |
| `history_info()` | `HistoryInfo { entries, text }`: `12 changes kept · the last 200, for 30 days` |
| `clear_history()` | Drops every entry; announces `history_changed` |

## The page (`src/history/`)

- Item → Show History… (`page:item.history`, `src/commands/historyCommands.ts`) and the detail strip's Show History
  button open the sheet for the selected row's file; both are off for rows without a file, for folders and while
  editing.
- `HistorySheet.tsx`: the file's entries (`useFileHistory`, read again on `history_changed`), each with its summary,
  time, change and other files, and Show Changes and Revert… on every row (they turn off while a comparison or plan
  is made).
- `ChangesSheet.tsx`: the diff of before and now in the review's layout (`LayoutSwitch` from `ReviewSheet.tsx`), with
  Back and Revert….
- Revert… opens `ReviewSheet` with the revert's plan; Apply writes it (`applyPlan`) and closes the history with a
  toast; when applying fails, an error toast shows and the list comes back, so the revert can be retried. Back drops
  the plan.
- `HistoryHost.tsx` shows the sheet, Show Changes or the review, and turns `history_failed` into an error toast;
  `state.ts` (`useHistory`) holds what is open; `actions.ts` the steps.
- Settings → Privacy & Data → History: what is kept and its limits (`useHistoryInfo`), and Clear History… after a
  confirmation.
