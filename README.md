# Claude Manager

My window into Claude Code on macOS: it shows what Claude Code loads into a session (CLAUDE.md files, rules,
skills, agents, hooks, MCP servers, output styles and settings, from my profiles, my projects, plugins and
managed settings), what each of them costs in context, and lets me change them safely.

Claude Manager reads Claude Code's own files in place and writes them only after I have reviewed the change as
a diff. It has no network code and no telemetry; costs are local estimates.

It is a local tool for one person on one Mac. Published as source, as-is: no releases, no binaries, no
support. To build it or port it, point a coding agent at [AGENTS.md](AGENTS.md).

![The main window: a skill's detail and cost beside everything the environment loads](docs/screens/main.png)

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

All screenshots show made-up demo data from the debug build (`scripts/dev/screens.sh`).

| | |
|---|---|
| ![The Environment page: totals and the cost tables by source and by type](docs/screens/environment.png) | ![The session preview: the text a new session starts with, source by source](docs/screens/session.png) |
| The environment at a glance | What a new session starts with |
| ![The Markdown editor on a CLAUDE.md, with a broken import underlined and warned about](docs/screens/editor.png) | ![A changed skill description reviewed as a diff with its cost change](docs/screens/review.png) |
| Markdown editing with checks | Every change is reviewed first |
| ![The Types view in the Dark appearance: every agent of every source side by side](docs/screens/types-dark.png) | ![Settings, Appearance](docs/screens/settings.png) |
| By type, in Dark | Default, Automatic, Light or Dark |

## Install

```sh
bun install
bun run release patch     # builds, signs and installs ~/Applications/Claude Manager.app and ~/.local/bin/claude-manager
```

## Command line

The command line asks the running app, so it sees what the window sees. `--json` anywhere on the line prints the
reply as one JSON line instead of text.

```sh
claude-manager                                # start the app or bring it forward
claude-manager open ~/code/acme               # show a project's environment
claude-manager open ~/code/acme --profile ~/.claude-work
claude-manager sources                        # the list by source; also: types, files
claude-manager types skills                   # one group, or a search: files "release"
claude-manager item skill release notes       # select an item and print its detail; --edit opens the editor
claude-manager file ~/.claude/CLAUDE.md       # select a file and print its detail
claude-manager session                        # what a new session starts with
claude-manager environment                    # totals, context windows, "Worth a look", the breakdown
claude-manager launch                         # open Claude Code in a terminal, in the open environment
claude-manager commands                       # every command id with its key and title
claude-manager command page:view.files        # run a command as its menu item does
claude-manager command app:settings: shortcuts  # a command family with its argument
claude-manager status --json                  # version and whether the window shows
claude-manager quit
```

All of it is in [docs/cli.md](docs/cli.md).

## License

MIT
