# Robustness

Rules for new code. The failure behind each rule and the code to copy are in the `burrow` plugin's
`app-blueprint` skill, `references/hardening.md`.

## Threads and timers
- A command that touches a file, a database, a subprocess, the tray or a menu is `async` and blocks on the
  blocking pool. Sync commands only read memory.
- Menu, tray, window and shortcut calls run on the main thread; never hold a lock across one, and never take
  a lock on the main thread that a worker holds across one.
- Check and act under one lock ("is it busy" and "mark busy"; read and save through the store's `update`). Busy flags
  clear in a drop guard.
- A background result is stored only if the context it started in is still current; overlapping loads run
  one in flight, one queued.
- Tokio intervals set `MissedTickBehavior::Delay`; a debounce has a maximum wait; a hidden window stops its
  polls and catches up when shown; no subprocess on a timer while its subject is closed.

## Files and data
- Atomic writes use a random temp name opened with `create_new`. Files with the owner's data are 0600
  themselves. Never change the mode of a folder the owner picked.
- Only the app's own process repairs, migrates or moves a file aside; a CLI or helper opens read-only. A
  launch without the instance lock fails.
- After the commit, a failed follow-up step is logged and the command succeeds. A delete forgets everything
  that pointed at the deleted id.
- Sizes, counts and settings read from a file are clamped before use; text is cut on character boundaries.
- SQLite: write transactions begin immediate; per-write lookups use an index; a sync cursor is never later
  than the start of its run.

## Outside
- Links navigate and prefill; they never write, send, delete, pause, run or quit.
- A command takes the narrowest argument that does its job: a path the native panel returned, never one
  the page names; one URL check per app. Every registered command has a caller.
- Content of a folder the owner did not write is untrusted: regular files with a size cap, real paths, and
  nothing it names runs without a click.
- Subprocesses go through the one helper (timeout, kill, bounded readers, output cap). `--` before values
  from data; every word of a shell line is quoted.
- Logs carry kinds, ids, counts and lengths: no titles, names, paths, URLs, parser or server messages, and
  no `{e}` of an `AppError` (log its kind).
- One function answers each format question; a guard lives in the function every path calls.

## Page
- The key handler skips window keys under an overlay, ignores `e.repeat` for writes and Return during IME
  composition. The in-flight guard sits in the action, not on the button.
- A view of one entity has `key={id}`; list state is keyed by id, never by index.
- Queries live in `src/queries/` with a key some event invalidates; nothing acts on placeholder data.
- A draft follows a value changed from outside; an error is stored with its subject; a selection is cleared
  with its rows.
- Setters return early for an equal value; memoized rows get stable props.
