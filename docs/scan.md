# Scan

`src-tauri/src/scan/` reads every item Claude Code would find for a profile and an optional project. It only
reads: files in place (paths from [`claude_paths`](data.md#claude-codes-files-claude_paths)) and, for the
Connectors, the text of `claude mcp list` (`connectors::McpList`), handed in once it is known. Which item wins over another and what it costs is the environment's
business, not the scan's ([environment.md](environment.md)).

## Entry point

`scan::scan(&Target) -> Scan`. `Target` is the `ClaudePaths`, the `Profile` and an optional `ProjectPaths`.
Each file source runs on its own scoped thread; the result lists the items in source order (`FILE_SOURCES` in
`scan/mod.rs`) and every `Problem` met. A broken file is a problem, never a failed scan; a panicking source is
logged and left out.

The scan never waits for `claude mcp list`: it health-checks every server and takes seconds. A fresh scan has
`connectors_pending` set; `Scan::add_connectors(listing)` appends the Connectors from the command's text (or a
`ConnectorsUnavailable` problem for its error) after the file sources and clears it. Who asks, when, and how
answers are kept is the environment's business
([environment.md](environment.md#the-open-environment-sessionrs)).

## The model (`item.rs`, `types.rs`)

| Type | Fields worth knowing |
|---|---|
| `Item` | `id` (`<source key>/<type id>/<file>[#entry]`, stable across scans), `item_type`, `source`, `name` (human), `slug` (how Claude Code addresses it), `path`, `extra_files` (a skill's other files), `description`, `fields` (frontmatter), `body` (raw Markdown after the frontmatter), `config` (the JSON entry of a hook, MCP server or settings file, or what `claude mcp list` reported), `imports`, `paths` (rule globs), `read_only`, `notice`, `origin` (synced skills), `modified` (memory notes) |
| `Source` | `Managed`, `Synced`, `User`, `Project`, `ProjectLocal` ("Project (Only You)"), `Memory`, `Plugin { id }`, `Connectors`; `key()`, `label()`, `read_only()` (Managed, Synced, plugins, Connectors) |
| `ItemType` | CLAUDE.md file, rule, skill, agent, command, hook, MCP server, output style, settings file, memory note |
| `TYPES` | the type table: id (`mcp-server`), label, plural, aliases (`mcp`, `server`); `type_named` |
| `Import` | an `@path` reference, its resolved path, `ImportState` (Loaded, Missing, Unreadable, TooDeep), the imported text, nested imports |
| `Problem` | `path`, `ProblemKind` (Unreadable, InvalidFrontmatter, InvalidJson, BrokenImport, ConnectorsUnavailable), `message`, `item` (the item id when the file still made one) |
| `PluginInfo` (`Scan::plugins`, `sources/plugin_info.rs`) | each installed plugin that applies, on or off: id, manifest `name`, root, `enabled`, version (the manifest's, else the install's), description, marketplace and its source from `plugins/known_marketplaces.json` (`github.com/<repo>`, a URL or a folder), the install's `scope`, and `switches`: the settings files that name it in `enabledPlugins` (User / Project / Local settings), the last deciding |

Human names come from `names::humanize` (`write-sql-query` → "Write SQL query"); frontmatter `name` wins for
output styles and memory notes, the memory index is "Memory index".

## Sources (`scan/sources/`)

| Source | Reads |
|---|---|
| `managed` | the managed `CLAUDE.md`, `.claude/` items, `managed-settings.json`, `managed-settings.d/*.json`, `managed-mcp.json`; the profile's `remote-settings.json` ("Server-managed settings") and `policy-limits.json` |
| `synced` | `skills/synced/<origin>/<skill>/SKILL.md` (origin from the folder's `manifest.json`), `plugins/synced/<origin>/<plugin>/` |
| `user` | the profile's `CLAUDE.md`, item folders, `settings.json` with its hooks, user MCP servers in `.claude.json` |
| `project` | `CLAUDE.md` of each parent folder (up to, not including, `/` or a made-up world's root), `CLAUDE.md`, `.claude/CLAUDE.md`, nested `CLAUDE.md` in subfolders (hidden and build folders skipped, at most 60 000 entries looked at), `.claude/` items, `settings.json` with its hooks, `.mcp.json` |
| `local` | `CLAUDE.local.md`, `settings.local.json` with its hooks, local MCP servers in `.claude.json` → `projects.<path>.mcpServers` |
| `memory` | `projects/<encoded>/memory/`: `MEMORY.md` (only its first `MEMORY_INDEX_LINES` load) and the other notes |
| `plugins` | each plugin in `installed_plugins.json` (the install for the project, else the one for no project), on or off: `enabledPlugins` of user → project → local settings, the last that names it wins, none means on. Its item folders, `hooks/hooks.json`, `.mcp.json`, and `hooks` / `mcpServers` in the manifest; items named `plugin:item`; its `PluginInfo`. The environment keeps the items of a plugin that is off from loading |
| `built-in connectors` | the built-in `claude-in-chrome` server (Source Connectors, health connected, status "Enabled") when the profile's `.claude.json` has `claudeInChromeDefaultEnabled: true`; `claude mcp list` never prints it |
| `connectors` | `claude mcp list` (parsed by `connectors::listing::parse_mcp_list`), minus servers a file configures (the built-in Chrome server included) and `plugin:` servers; failure or timeout is a `ConnectorsUnavailable` problem. Every server is kept with its health; the environment decides which load |

MCP servers a file configures that are switched off for the project in `.claude.json` (`disabledMcpServers`,
`disabledMcpjsonServers`) are left out; connectors switched off there stay, the environment marks them.

Hooks on the events whose output Claude Code adds to the context (`CONTEXT_HOOK_EVENTS` in `config.rs`:
SessionStart, UserPromptSubmit, PostToolUse, SubagentStart; `hook_adds_context`) cost nothing fixed; the list
shows `varies`, the detail "Adds its output to the context", and the overview counts the active ones.

## Markdown items (`claude_dir.rs`, `derive.rs`, `context.rs`)

What an item takes from its frontmatter and body (description, a rule's globs, a declared slug or name) is set
in one place, `derive::fill`, which `scan::reparse` uses too, so an edited item reads as the scan reads it.

- Skills: `skills/<folder>/SKILL.md` directly in the folder; slug = frontmatter `name`, else the folder.
- Agents (`agents/**/*.md`, 3 deep): slug = `name`, else the file name.
- Output styles (`output-styles/*.md`) and memory notes: slug = the file name (a note's path inside `memory/`);
  name = `name`, else the slug in words (the memory index is always "Memory index").
- Commands (`commands/**/*.md`, 4 deep): slug = path with `:` for `/`; description falls back to the first
  line; `notice` = `COMMAND_NOTICE` (Claude Code merges commands into skills).
- Rules (`rules/**/*.md`, 5 deep): slug = path inside `rules/`, `paths` from the frontmatter, imports.
- CLAUDE.md files: no frontmatter; the whole text is the body; imports. Inside the profile or project folder
  the slug and the name are the path relative to it (`CLAUDE.md`, `.claude/CLAUDE.md`, `docs/CLAUDE.md`,
  `CLAUDE.local.md`). Outside it the slug is the path with the home written as `~`
  (`claude_paths::tildify`) and the name says where it is: the managed one
  is `CLAUDE.md` (its source says where), a parent folder's is `CLAUDE.md in <folder>`
  (`context::parent_folder_name`).

## Frontmatter (`frontmatter.rs`, `schema.rs`, `schema.json`)

YAML through `serde_yaml_ng`. `parse` splits a leading `---` block from the body; an unclosed block, invalid
YAML or a block that isn't a mapping gives no fields, the body, and an `InvalidFrontmatter` problem. Fields
come in the order of the bundled schema for the type, then unknown fields in file order (kept, not flagged).
`text`, `list` (YAML list or comma-separated) and `flag` read fields. `schema.json` lists each type's fields
with label, kind (string, text, boolean, enum, csv, list), description and limits (`listsTools` marks the fields
whose entries are tool names; it stays out of the IPC types), plus the validation's `tools` catalog (Claude Code's
built-in tool names) and `vaguePhrases` ([editing.md](editing.md)); it is never fetched.

## Imports (`imports.rs`)

`find_imports`: `@` at the start of a line or after a space or `(`, followed by a reference with a `/` or a
file extension; code spans and fenced blocks don't count; trailing punctuation is dropped; each once. Its line
walker (`code_free_lines`: lines outside fences with their byte offsets, code spans blanked byte for byte; a
span opened by n backticks closes only at n backticks) and
`at_references` are shared with the validation's broken-reference check (`edits::draft::lint::references`).
`resolve` follows them relative to the importing file (`~/` from the home folder), at most `MAX_IMPORT_HOPS`
(4) deep, skipping circles; missing, unreadable and too-deep imports become `BrokenImport` problems of the
item, on the importing file. Files in a cloned project name what is read, so every read of the scan goes through
`files::read_file`: regular files only (a link to a device or a pipe is unreadable) up to `MAX_FILE_BYTES`
(16 MB), and one file's imports stop after `MAX_IMPORTS_PER_FILE` (500) reads.

## `claude mcp list`

`ClaudeCli` (`connectors/mod.rs`) stops the command after 90 seconds (`with_timeout` for another limit),
reading its output meanwhile up to 512 KiB. Burrow's `process::Run` runs it in its own
process group, without a parent Claude session's `CLAUDE_*`, `ANTHROPIC_*`, `ENABLE_CLAUDEAI_*` or `CLAUDECODE` variables (`in_fresh_environment`, through `Run::env_remove`; `CLAUDE_CONFIG_DIR` is set again for a profile other than the default), so stopping it (SIGTERM, SIGKILL after 2 seconds) also stops the servers it started, and waits
for its output only 500 ms once it ended, since a server it left running can hold the pipes open. `parse_mcp_list` reads `name: target - <symbol> Status[ — issue]` lines,
strips terminal colors, finds the status at the last ` - ` followed by a status symbol, tells transports
apart (` (HTTP)`, ` (SSE)`, a bare URL is a claude.ai connector, else a command) and health (connected, needs
authentication, failed, pending, disabled, unknown).

## Performance

`test_support::large::generate(root, Size::LARGE)` writes a large world (hundreds of skills, rules, agents and
commands, a four-file import chain with fan-out that reaches the five-hop limit, nested CLAUDE.md files, memory notes, a plugin) for the
`#[ignore]` tests in `scan/mod.rs`, one of which times the scan.
