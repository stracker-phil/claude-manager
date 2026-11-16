# 0022. The debug build is a separate app on demo data

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `debug-build-on-demo-data`);
reference implementation: Taskboard ADR 0011 (identity consts) and TimeTracker ADR 0031 (first-run seed,
`_REAL_` switch).

## Context

The repository is public, and screenshots, e2e runs and agents drive the debug build. Claude Manager's real
input is the owner's Claude Code setup: CLAUDE.md files, memory, skills, plugins, MCP servers, project paths.
None of it may appear in a debug run, and a debug build must never write to it.

## Decision

The debug build is its own app: "Claude Manager (Debug)", `com.philippstracker.claude-manager.debug`, scheme
`claude-manager-debug`, its own config dir, socket, lock and logs; it runs beside the release app and is never
installed. `lib.rs` `IDENTIFIER`, `APP_NAME`, `LINK_SCHEME` are cfg consts tested against both Tauri configs.
On first launch with an empty data folder it builds a made-up Claude Code world inside its own data dir
(`test_support/demo/`): a home with two profiles, a managed-settings folder, two fictional projects with
CLAUDE.md, rules and local settings, and plugins with skills, agents, hooks and MCP servers. `claude-manager
dev seed --yes` starts over.

Every outside source is faked by default: the Claude Code roots point into the demo world, `claude mcp list`
is a stand-in, Launch Claude Code records the request and shows it in a toast. `CLAUDE_MANAGER_REAL_CLAUDE=1`
reads the real roots for checking scan code, read-only (plans can't be applied);
`CLAUDE_MANAGER_REAL_LAUNCH=1` opens a real terminal.

- Rejected: one shared identity.
- Rejected: a shared data folder plus a flag.
- Rejected: seeding by hand.
- Rejected: reading the real `~/.claude` in debug by default.

## Consequences

- Screenshots and agent sessions only ever show the demo world.
- Every new outside source needs a fake and a switch in the same step.
