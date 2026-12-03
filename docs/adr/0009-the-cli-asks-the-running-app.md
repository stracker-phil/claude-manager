# 0009. The CLI is the app binary and asks the running app

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `cli-asks-the-running-app`). Changed
2026-12-03: the lock, the handoff and the socket come from Burrow (`burrow_core::instance`, `burrow_core::ipc`), no
longer a copy of the sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

The prototype installed a POSIX shell script that encoded arguments into a URL and ran `open -g`; it could not
return data, and every option had to be validated twice (script and app).

## Decision

The app binary is also the CLI (`claude-manager`). The first process binds `claude-manager.sock` (0600, peer- uid
check) and holds `claude-manager.lock` in the config dir. A second process parses argv with clap, sends one JSON
line, prints the reply (`--json` for machines) and exits. `show`, `open [<folder>] [--profile <dir>]`, `focus` and
a bare launch start the app; other subcommands (`item <type> <name>`, `launch`, `status [--json]`, `quit`) exit 2
with "isn't running". `--hidden` starts without a window; debug builds accept `eval`.

- Rejected: a shell script around `open` (the prototype).
- Rejected: a CLI that reads Claude Code's files itself.
- Rejected: `tauri-plugin-single-instance` (argv lands in logs).
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- One implementation of every action; the CLI and the window agree.
- `--json` output that a sibling reads is a contract (ADR 0011).
- The lock, the handoff and the socket's framing come from Burrow (`burrow_core::instance`, `burrow_core::ipc`);
  the messages, the `{ kind, message }` error and the printing stay the app's. A line the app cannot read is
  answered with an "unknown request" error instead of no answer.
