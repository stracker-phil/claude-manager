# 0047. Removed items go to the Trash, and entries are cut out as text

## Status

Accepted (2026-12-01).

## Context

Claude Manager could change and move items but not remove them. Stale MCP servers and hooks were especially
awkward: they are entries inside a JSON file, so the only way to remove one was editing the whole file. Removing
is the most destructive change the app makes, and `.claude.json` is rewritten by Claude Code all the time.

## Decision

Remove… is a plan like every other write (ADR 0015), reviewed in the same sheet and applied through `FileWriter`
(ADR 0007).

- A file item, or a skill's whole folder, goes to the Trash (`FileChange::Trash`, `NSFileManager`
  `trashItemAtURL`), so Finder's Put Back works. The change carries the fingerprint of every file it moves, and
  a folder that gained a file since planning refuses it.
- History records a trash as the removal of each file, with its bytes. Revert restores them from the history, so
  it works even after the Trash is emptied. The copy in the Trash stays where it is.
- An MCP server or hook is cut out of its JSON file as text: the entry and one separating comma go, and every
  other byte stays. The result must parse and equal the parsed file minus that entry, or nothing is planned.
  A hook's event goes too when the hook was its only matcher group.
- Debug builds trash into `Trash/` inside their own data folder, and unit tests into a temp folder
  (`TrashBin::Folder`). Neither touches the owner's Trash.

- Rejected: deleting files outright and relying on History alone. The Trash is where a Mac user looks first.
- Rejected: re-serializing JSON files with serde. Key order and layout would change, and the diff would show the whole file.

## Consequences

- Removing an MCP server leaves its name in `disabledMcpServers` / `enabledMcpjsonServers` lists. Claude Code
  owns those lists, and a stale name there is harmless.
- A removed skill can come back twice: from the Trash and through Revert. Either one works.
