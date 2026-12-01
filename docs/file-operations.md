# File operations

New Item, New File, Duplicate, Move, Rename, Convert to Skill and Remove. Each is a plan reviewed in the same sheet as an
edit and applied by id ([ADR 0015](adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)); every write goes
through `FileWriter` ([ADR 0007](adr/0007-one-write-path-for-app-data-and-claude-code-files.md),
[data.md](data.md#writing-claude-codes-files-editswriter)). Rust: `src-tauri/src/edits/ops/`; the page:
`src/operations/`.

## Places (`ops/places.rs`)

`Places` lists where items may go: each discovered profile's user folder (`User · Default`, `User · Work`), then
the open project and each recent project that still exists, each as `Project · <name>` and `Project (Only You) ·
<name>` (only a CLAUDE.md file goes there: `CLAUDE.local.md`). The page names a place as `PlaceRef { kind, root }`;
`Places::resolve` accepts only listed places (`invalid` otherwise). `Place::type_dir` and `Place::claude_md` say
where each type lives; `Place::environment` is the environment that shows what lands there (a user folder with the
open project, a project with the open profile). `PlaceInfo.current` marks the places of the open environment.
`Place::holds` keeps every target inside the place's folder: an absolute path without `..` below its root, still
inside once links are resolved (a type folder that links elsewhere counts as the place's own); New Item and every
transfer refuse a target outside ("It would land outside …").

## New Item (`ops/new_item.rs`)

`new_item_form(hint)` preselects the type from the selected row (or a Types-mode group) and the place from the row's
source (or a Sources/Files-mode group), else Skill in the open profile. Types: Skill, Agent, Rule, Output style,
CLAUDE.md file. `check_new_item(request)` returns an `OperationCheck { target, errors, warning }`:

- `name`: required (not for CLAUDE.md); a skill's or agent's is lowercase words joined by hyphens, at most 64
  characters; a rule's or output style's is a file name (`.md` optional); "… already exists" when the file — for a
  skill its folder — exists. A CLAUDE.md file that exists blocks on `place`.
- `description`: required for skills and agents; the schema's rules (length, one line) through `draft::errors`.
- `paths` (rules, "Applies to"): the schema's list rules.
- `place`: not a listed place, a type the place doesn't take, or a read-only location (the writer's policy).
- `warning`: an item of the same type and name elsewhere in the environment ("Claude Code uses only one of them").

The file's text is a template per type (`template`), its frontmatter (`name`, `description`, `paths`) written by
`draft::compose` from an empty file, so it reads back as drafted. The plan is one `Create` ("New file").

## New File (`ops/new_file.rs`)

`new_file_form(row)` takes a folder row, or the folder of a file or item row. The folder must lie in the open
profile, the open project's `.claude/` or its memory folder, be listed by Files mode, and pass the writer's
policy (`read_only` otherwise). The name is one file name (no `/`, `:`, leading dot or surrounding spaces); the
file is created empty.

## Duplicate, Move, Rename, Convert to Skill (`ops/transfer/`, `ops/source.rs`)

`transfer/mod.rs` holds the requests, the form and the plan; `transfer/evaluate.rs` the place, name, target and
check; `transfer/files.rs` the planned files; `transfer/rewrite.rs` the item's new text.

`transfer_form(operation, id)` starts from a skill, agent, rule, output style, command or CLAUDE.md file (an item
row or its `file:` row):

| Operation | Place | Name | Source |
|---|---|---|---|
| Duplicate | any place that takes the type; default the item's own (then `<name>-copy`, `-copy-2`, …; `invalid` when all are taken) | editable | any, read-only ones too (only read) |
| Move | any other place that takes the type | kept | the owner's, writable |
| Rename | its own | editable; not a CLAUDE.md file | the owner's, writable |
| Convert to Skill | its own | editable, default the command's with its folders (`commands/git/status.md` → `git-status`) | a command whose frontmatter parses, writable |

An item's own name is its folder's (a skill) or its file's without `.md`, never the `name` its frontmatter
declares, so a declared name can't steer where files land: a skill in `skills/foo/` declaring `name: bar` moves as
`skills/foo/`. A new name follows New Item's rules; a kept one must still be a plain file name. A command whose
frontmatter doesn't parse blocks Convert in the check. Moving or copying a CLAUDE.md file or rule to another folder
warns when one of its relative `@imports` resolves now but wouldn't from there.

A source that is removed (Move, Rename, Convert) must pass `target::resolve` (the editor's read-only reasons:
managed, synced, plugin items, read-only locations, the real files in a debug build) and the writer's policy for
every file and folder; it must not be a symbolic link, nor hold one (a move would delete files that live
elsewhere). A copy reads through linked files. A skill takes its whole folder along (hidden files included,
Finder's `.DS_Store` left out; at most 500 files and 50 MB). Rules, agents and commands keep the subfolder below
their type's folder.

The item's file gets its new text where it changes: a skill's or agent's declared `name` follows a new name
(`with_declared_name`, through `draft::compose`, so only that line changes; a kept name leaves the text alone); a command becomes a skill with
`name` set and a description (its own, its first line, or its name). That file is a `Create` shown as a diff
against the source; every other file is a `Copy` (bytes and permissions). A move then deletes each source file
(`Delete` with its fingerprint) and removes the folders it emptied (`RemoveDir`, the skill folder's subfolders
first, up to but not including the type's folder). Copies come first, so the sources go only after every copy is
in place; `Plan::apply` pre-checks everything before the first write ([editing.md](editing.md#plans-editsplan)).
Nothing is overwritten: a taken target blocks in the check and again in the writer. When a write still fails,
`plan/apply.rs` removes the files the plan added and the folders it made for them (each only when empty), so
"Nothing was changed" holds.

## Remove (`ops/remove/`)

Item → Remove… and the row's right-click menu (shown in red) offer it on rows Rust marks `removable` (`ListRow`):
an item that isn't read-only, or a `file:` row whose own item (a settings file, or the file's only item) isn't.
`plan_removal(id)` refuses like Edit (`target::read_only_reason`: managed, synced, plugin and connector items; the
real files in a debug build; the writer's policy) and like Move for links (`source::read_file`, `folder_files`).
It opens straight into the review, with Cancel and Remove ([ADR 0047](adr/0047-removed-items-go-to-the-trash.md)):

| Item | Plan |
|---|---|
| Skill | one `Trash` of its folder, listing every file's fingerprint; the review shows SKILL.md as removed ("Moves to the Trash with its folder · N files") |
| Any other file item (rule, agent, command, output style, memory note, CLAUDE.md, settings file) | one `Trash` of the file |
| MCP server | a `Write` of its JSON file without the entry: `mcpServers.<name>` in `.mcp.json` or the profile's `.claude.json`, `projects.<open project>.mcpServers.<name>` for a local one |
| Hook | a `Write` without its matcher group (`hooks.<event>[i]`, from the item id's `#<event>/<i>`); the event goes too when it was the only group |

Folders the trashed item leaves empty below its type's folder are pruned (`folders_left`). `json_entry::remove`
cuts the entry and one separating comma out of the text: every other byte stays, and the result must equal the
parsed file minus the entry (`internal` otherwise). An entry that no longer matches the scanned item is a
`conflict`. The cost change goes to zero. `apply_removal(id)` applies and records it like any plan and returns
the toast; the page lets go of the selection.

## Uninstall Plugin (`ops/remove/plugin.rs`)

Item → Uninstall Plugin…, a plugin item's right-click menu (in place of Remove…) and a plugin's sidebar group's
right-click menu offer it (`ListRow.plugin`, `SidebarGroup.plugin`). `plan_plugin_removal(plugin_id)` plans,
`apply_removal(id)` applies ([ADR 0048](adr/0048-uninstalling-a-plugin-is-a-plan.md)):

| File | Plan |
|---|---|
| `plugins/installed_plugins.json` | a `Write` without the install that applies (`scan::install_for`): the whole `plugins.<id>` member, or its array element when other installs remain |
| the scope's settings file (user, project or local) | a `Write` without `enabledPlugins.<id>`, when it names the plugin; other settings files keep it ("Project settings still name it") |
| the install folder | one `Trash`, only inside the profile's `plugins/cache` and used by no other install, then the cache folders it empties; otherwise "The plugin's files stay in …" |

The cost change sums the plugin's listed items (`removal_cost_of_all`). After applying, a selected plugin group
gives way to All Items. The writer's policy allows `installed_plugins.json` and `plugins/cache` inside the
otherwise read-only `plugins/` (`ClaudePaths::plugin_install_paths`).

## Applying and landing

`apply_operation(id)` applies the plan and returns its `Landing { path, profile, project, label, inCurrent,
message }` (`Landing::after_apply`): `inCurrent` judged against the environment open at that moment, `message` the
toast (the plan's summary, with ` in <place>` when it went elsewhere); `environment_changed` (`applied`) follows.
`landing_row(path)` (`ops::landing_row`) says where the page goes: `{ kind: "item", item }` to select its item as
Go To does, else `{ kind: "file", mode, sidebar, selected }`, its `file:` row in Files mode. The page
(`operations/actions.ts`) only applies it; a result elsewhere gets a success toast with Show, which leaves the
editor (asking about unsaved changes), opens that environment with `select_environment(profile, project)` and
selects it.

## The page (`src/operations/`)

`useOperations` holds the open sheet with Rust's form and the request typed so far, the latest check and the
request it was for, the touched fields (an error shows once its field was touched; place errors at once), the
review's plan and `busy`. `OperationsHost` shows the sheet, or the review (`src/review/ReviewSheet.tsx` with Back to
the sheet);
Rust checks the request 150 ms after it changes, and the primary button checks again first when the latest check
is older than the request. Every row of a sheet keeps its place for every type (unused ones turn off), and the
error, target and warning lines keep their height, so nothing moves while the checks come and go
(`scripts/dev/e2e.sh` opens New Item twice and types into it).

Which operations a row offers comes from Rust: `ListRow.operations` (`ops::offered`) lists Duplicate, Move and
Rename for item and file rows, and Convert to Skill for a legacy command; folders and imports have none.
`operations/offers.ts` reads it for the row menu (`operations/rows.ts`, entry labels taken from
`OPERATION_COMMANDS` by id) and the commands' `when` rules (`commands/operationCommands.ts`).
