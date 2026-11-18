# 0043. Session logs measure what sessions really use

## Status

Accepted (2026-11-18).

## Context

The sidebar showed a 200k and a 1M bar and "Model setting: opus": the windows were fixed, the model was only the
`model` setting, and Claude Code's own share (system prompt, tools, what it adds) was a fixed 16k estimate. A real
session started with about twice that. Claude Code writes a log per session
(`<profile>/projects/<project>/<session>.jsonl`): the model each answer came from, the context each request
carried, compactions with the context they held, and the context added before the first answer. The format is
internal and undocumented.

## Decision

The app reads the session logs in place, read-only, as the measure of what sessions really use (`sessions/`).
The model is the one the project's latest session ran on; the window is 1M when the `model` setting has `[1m]` or
a recent session on that model carried more than 200k; the core is what the latest session started with less
its first prompt and what its own log shows for the instructions files, listings and MCP tool names, so it
stays put while the items change. Every value falls back to the settings: the `model` setting,
Settings → Claude Code's context window (one of 200k and 1M) and core share. One bar shows the window a session
gets. Logs are read best effort: a line or a field the reader doesn't recognize is skipped, never an error, and a
large log is read only at its start and end.

- Rejected: settings only (a default model and window); they go stale as soon as the owner switches models.
- Rejected: a table of models and their windows; it needs an update with every model and still guesses.
- Rejected: watching the logs; they change with every answer, and the measure only needs the latest session
  when the environment is scanned.

## Consequences

- The numbers follow what Claude Code really did, and change when its log format does; then the settings decide.
- A project without sessions, or a session too short to show its window, uses the settings.
- The debug build's demo world has made-up session logs.
