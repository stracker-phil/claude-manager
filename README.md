# Claude Manager

My window into Claude Code on macOS: it shows what Claude Code loads into a session (CLAUDE.md files, rules,
skills, agents, hooks, MCP servers, output styles and settings, from my profiles, my projects, plugins and
managed settings), what each of them costs in context, and lets me change them safely.

Claude Manager reads Claude Code's own files in place and writes them only after I have reviewed the change as
a diff. It has no network code and no telemetry; costs are local estimates.

It is a local tool for one person on one Mac. Published as source, as-is: no releases, no binaries, no
support. To build it or port it, point a coding agent at [AGENTS.md](AGENTS.md).

> Work in progress: the app is being built step by step; this page grows with it.

## What it does

- **One environment at a time:** pick a profile (`~/.claude` or another `CLAUDE_CONFIG_DIR`) and optionally a
  project; Claude Manager resolves what a session there would load, which item wins where two collide, and
  which plugins bring what.
- **Three ways to look:** by source (Managed, User, Project, Project (Only You), each plugin), by type, or as
  the files on disk, with the selection kept when switching.
- **What it costs:** every item shows what it adds to every session, and what it adds when Claude uses it; the
  status bar shows the environment's total, and the session preview shows what a new session starts with.
- **Safe edits:** edit an item's properties and body, create, duplicate, move, rename or convert items; every
  change is shown as a diff with its cost change before it is written, and can be reverted the same way.
- **Keyboard first:** every action has a menu item, a palette entry (⌘K) and a rebindable key, and the
  `claude-manager` command line does what the window does.

All screenshots show made-up demo data from the debug build.

## Install

```sh
bun install
bun run release patch     # builds, signs and installs ~/Applications/Claude Manager.app and ~/.local/bin/claude-manager
```

## Command line

```sh
claude-manager                       # show the window
claude-manager open ~/code/acme      # show a project's environment
claude-manager status --json
claude-manager quit
```

## License

MIT
