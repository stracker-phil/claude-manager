# Editing

How the owner changes an item or a file: the editor in the detail pane, the plan Rust makes of a draft, the
review sheet and the one write ([ADR 0007](adr/0007-one-write-path-for-app-data-and-claude-code-files.md),
[ADR 0015](adr/0015-edits-are-planned-reviewed-and-applied-by-id.md)). Rust: `src-tauri/src/edits/`; the page:
`src/editing/`.

## What a row edits (`edits/target.rs`)

`target::resolve(context, row id)` names the file and how it is edited (`EditKind`):

| Row | Edited as |
|---|---|
| A Markdown item (CLAUDE.md, rule, skill, agent, command, output style, memory note), or its `file:` row | `Markdown(type)`: the schema's fields and the body; a CLAUDE.md file only its body |
| A settings file | `Text { json: true }`: the whole file, which must stay valid JSON |
| The `file:` row of a JSON file whose one item is a hook or an MCP server (a lone server's `.mcp.json`) | `Text { json: true }`: the whole file, as for a file with several entries |
| Any other file the environment knows (Files mode, an import) | `Text`: the whole file |

Refused with `read_only` and a reason (shown as Edit's tooltip through `ItemDetail.editBlocked`): items of
Managed, Synced, plugins and Connectors, files of read-only locations or imported by a read-only item, hooks and
MCP servers (entries inside a JSON file: edit the file in Files mode), folders ("A folder has no text to edit"),
and everything while a debug build reads the real files. The writer's `WritePolicy` is checked as well (`FileWriter::check`) and has the last word when
a plan is applied. A Markdown item whose frontmatter doesn't parse is edited as text (`draft::effective_kind`).
Files larger than `MAX_EDIT_BYTES` (512 KB) or not UTF-8 aren't edited.

## Drafts (`edits/draft/`)

`Draft` is what the editor holds: `Markdown { fields, body }` (every schema field of the type in order, empty
ones included, as `DraftValue` text, flag or list) or `Text { text }`.

- `draft_of` builds it from the file: the body without its leading and trailing blank lines (`body.rs`),
  `\r\n` as `\n`, a byte order mark left out.
- `compose` (`compose.rs`) makes the new text. A byte order mark stays (CLAUDE.md files too). Line endings
  follow the ones most of the file's lines use (`body::uses_crlf`); a body or text the draft shows unchanged
  keeps its bytes as they are, mixed endings included. Only the frontmatter lines of fields whose value changed are written again
  (`yaml.rs` `patch`); unknown fields, comments, quoting and blank lines stay; a list keeps the entry lines it
  had; a new field goes after the field the schema lists before it. A field emptied is removed; a block left
  empty is removed together with the blank lines that separated it from the body. A comma-separated field stays
  a string, a YAML list stays a list; a list with an entry that has a comma of its own (`src/{a,b}/**`) is
  written as a YAML list. The body goes back between
  the blank lines the file had, with the file's line endings. The result must parse back into the drafted
  fields, the file's unknown fields and the drafted body; otherwise the block is written anew from the fields
  (`yaml::serialize`), and if that doesn't read back either nothing is planned (`internal`).
- `errors` (`validate.rs`): required fields, `maxLength`, one line for string and enum fields, enum options
  (unless `allowCustom`), list entries (no comma in a comma-separated field), a skill's or agent's `name` as
  lowercase words joined by hyphens, a body that would read as frontmatter, JSON for JSON files. All rules
  apply only to fields the draft changed: a required field the file already lacks doesn't block saving another
  change, but emptying one that had a value does. `FieldError { field, message }`: the field's key, `body` or `text`.
- `lint/` (`lint::issues`, shared with reading): warnings and hints that never block saving, as
  `detail::facts::Issue { message, severity, field, ranges }`, worst first. `Subject` is the item's type, id,
  slug, path, frontmatter fields and body; the environment's items are its siblings (same type, active, not the
  item or a copy with its slug). The rules:
  - `description.rs` (skills, agents and commands): **overlap** (warning) when the description shares at least
    45% of its key words with a sibling's (Jaccard over lowercase words of 4+ characters without stop words; at
    most two, naming the sibling: "Claude may pick the wrong one"); **vague** (hint) for the first of the
    schema's `vaguePhrases` found as a whole word; **longer than most** (hint) when it has more than 1.5 × the
    median length of at least 4 siblings' descriptions.
  - `tools.rs` (warning): entries of fields marked `listsTools` in `schema.json` (`tools`, `allowed-tools`,
    `disallowedTools`) that are neither in the schema's `tools` catalog, nor a catalog tool with a specifier
    (`Bash(git log:*)`), nor an MCP name (`mcp__server`, `mcp__server__tool`, `*` allowed in the tool part).
  - name (warning): a skill's `name` that differs from its folder, an agent's or command's from its file.
  - `references.rs` (warning, field `body`, `draft::BODY_FIELD`): relative Markdown links and `@path` references
    outside code (the scan's own walker, `scan::imports::code_free_lines` and `at_references`; `%XX` decoded with
    `percent-encoding`) that resolve (from the file's folder, `~/` from home) to nothing; the message names the first line, `ranges` has
    every place in UTF-16 offsets of the body. While reading, files whose `@` imports the scan already reports
    (CLAUDE.md files, rules, memory notes) only get their links checked.
  - `paths` on anything but a rule (hint).

## Plans (`edits/plan/`)

`Plan { summary, files, cost }`: each `PlannedFile` holds its `FileChange` (a `Write` with the `Fingerprint`
of the content it was planned from; the file operations also `Create`, `Copy`, `Delete`, `Trash` and `RemoveDir`), its
`FileDiff` (with a `note` such as "Moved from ~/…" for a file an operation makes) and whether the review lists it
(`shown`: the sources a move deletes and the folders it prunes are not listed; the moved file says so).
`PlanView` is what the review shows (`changed` turns Apply off when nothing would change; a write that leaves the
content as it is changes nothing, every other change does).

`Plan::apply` (`apply.rs`) first runs `FileWriter::precheck` on every change, so a stale fingerprint, a taken
target or a read-only path refuses the plan before anything is written. When a write still fails midway, the
files the plan only added (`Create`, `Copy`) are removed again and the error says "Nothing was changed"; after a
change that altered or removed a file, the error lists exactly what was already done. The error keeps its kind.
`store::Plans::hold_landing` keeps an operation's `Landing` (the file it makes and the environment that lists
it) beside its plan ([file-operations.md](file-operations.md)).

- `diff.rs`: a line diff (common prefix and suffix, then the longest common subsequence; a middle larger than
  `MAX_COMPARED_PAIRS` shows as removed, then added). `lines` for the inline view (numbers in both files),
  `rows` for side by side (a change's removed and added lines paired), `hunks` (each change with
  `CONTEXT_LINES` around it), `firstLine` / `firstRow` (where the review opens). Lines compare with their
  endings.
- `cost.rs`: `CostChange { before, after, counted, text }`: the item read again from the new text
  (`scan::reparse`, imports as scanned; it derives description, globs, slug and name through `scan::derive`
  as the scan does, so a removed `name` falls back to the skill's folder or the agent's file name) and estimated before and after; `text` is
  `Every session ≈ 29 → 16 (−13) · When used ≈ 53 → 58 (+5)` or "The cost stays the same".
- `store.rs`: `Plans` holds at most `MAX_PLANS` (8) by id for `PLAN_LIFETIME` (30 minutes); `take` removes a
  plan to apply it (`not_found` once it is gone); every plan is dropped when the main window closes.

## Commands (`edits/commands.rs`, `edits/editor.rs`)

| Tauri command | Does |
|---|---|
| `item_draft(id)` | `EditForm`: the draft, the specs, fields the schema doesn't know (`kept`, shown, saved as they are), the field the title edits (`name` for skills, agents and output styles), the source editor's `language`, the file's fingerprint (`base`) and the first check |
| `check_draft(id, draft)` | `DraftCheck { errors, issues, byField, unplaced, cost }`: `issues` are the lint's warnings and hints on the composed file and the drafted body, worst first (Next Issue's order); `byField` the same grouped by the form field they show under (a schema field, a kept field, `body` or `text`, `editor::place`), `unplaced` those about no field of the form; each missing when empty; nothing is written |
| `plan_item_edit(id, draft, base)` | `conflict` when the file no longer matches `base` (changed on disk since editing began), the first error as `invalid` with its `field`, else the plan, held by id |
| `apply_plan(id)` | Writes it through `FileWriter` (`conflict` when a file changed since planning, `read_only` per the policy) and records it in the history ([history.md](history.md)), then scans again and emits `environment_changed` (`applied`) |
| `discard_plan(id)` | Drops it |
| `review_layout`, `set_review_layout(layout)` (`list/commands.rs`) | Inline or side by side, kept in `ui.json` beside the window state |
| `set_unsaved_changes(unsaved)` | While set, closing the main window and Open Project… ask the page (`editor.confirmClose`, `editor.confirmOpenProject`) instead |

## The page (`src/editing/`)

- `state.ts` (`useEditor`): the form, the draft, the latest check, the field error the last save was refused
  with (`saveError`, until the next check), the review's plan and layout; `isDirty`, `isEditing`, `errorFor`
  (the check's error for a field, else the save's), `issuesFor` and `unplacedIssues` (Rust's placement, looked up),
  `editingIssues` (errors first, then warnings and hints, for Next Issue).
- `actions.ts`: Edit, Cancel (asks when dirty), Save and Show Changes (both plan and open the review), Back to
  Editor (drops the plan), Apply (writes it, then opens the editor again on the saved file), the questions
  before closing the window or opening a project, `leaveEditing` for the profile and project pickers.
- `useEditorSync.ts`: restores the layout; `useUnsavedChangesSync` reports unsaved changes to Rust;
  `useSelectionGuard` ends editing when the selection leaves the edited row, and with changes puts the list back
  (`revertList`), asks, and moves on only after Discard; `useEnvironmentChangeGuard` closes the editor when
  another environment opens.
- `ItemEditor.tsx`: the title in place, the description as the lead, `EditableProperties.tsx` (the property
  table with a control per field: text, a menu of options, Not set / On / Off, `TokenField.tsx` for lists;
  unknown fields as they read), the body in `MarkdownSourceEditor.tsx`; errors, then warnings and hints, under each
  field (`FieldMessage`; `EditorHeader` shows the unplaced ones under the head); the cost change in the head,
  checked again 200 ms after typing stops. The body's issue ranges are underlined (`marks`, `sourceView.ts`
  `setIssueMarks`: a mark decoration `cm-issue cm-issue--<severity>` that moves with edits until the next check).
  It publishes its errors and issues for Next Issue (`src/issues/`), which focuses the field's control
  (`data-issue-field`, place names in `src/issues/places.ts`), selects the body range (`useEditorReveal`, `reveal`,
  `selectRange`; the body's start for an issue without one) or scrolls to and washes the unplaced list.
- `MarkdownSourceEditor.tsx`: the body (or a text file's whole text) as plain source in CodeMirror 6, with the
  textarea's contract: `value`, `onChange`, the accessible name (`Body` / `Text`) on its text box, `invalid`; a
  `value` from outside replaces the text outside the undo history; its height follows the text. Rust decides
  the `language` (`EditForm.language`, `SourceLanguage` in `edits/editor.rs`): Markdown for Markdown items, also
  one edited as text because its frontmatter doesn't parse, and `.md` files; plain for other text. CodeMirror
  loads on first use (`sourceView.ts`, its own chunk), into a field that already has its 160px minimum, so
  nothing jumps; the text box appears once it has loaded. `sourceExtensions.ts`: history, drawn selection, line wrapping,
  find (⌘F, in a panel at the top), the default, history, search and fold keymaps, Edit menu Undo/Redo routed to
  the editor's history; no `indentWithTab`, so Tab keeps moving the focus. `markdownSyntax.ts`: GitHub-flavored
  Markdown from `markdownLanguage` (not `markdown()`, which would bundle the HTML, CSS and JavaScript parsers),
  a `Frontmatter` node for a `---` block on the first line, syntax as `syntax-*` classes (colored in
  `editing.css` with the palette's `--md-*` tokens), list continuation on ↵ and folding by heading. Only
  classes and marks: every character stays visible; a fold is the only thing that hides text, and only on ⌥⌘[.
  CodeMirror's own CSS lives in `src/styles/codemirror.css` (see `architecture.md` → Webview hardening).
- `src/review/ReviewSheet.tsx` + `DiffView.tsx` (shown by `ReviewHost.tsx`): the summary and file, Inline / Side by Side, the diff scrolled to the first
  change, the cost change in the footer, Back to Editor (Esc) and Apply (⌘↩).

The Item menu's Edit (⌘E), Save (⌘S) and Show Changes (⇧⌘D) are page commands (`src/commands/editCommands.ts`):
Edit while a row is selected and not edited, Save and Show Changes while it is (`isEditing`); why a row can't be
edited comes from Rust. The detail strip's first slot
holds Edit, or Cancel · Save while editing; Outline and Show Source turn off while editing.

New Item, New File, Duplicate, Move, Rename and Convert to Skill: [file-operations.md](file-operations.md).
`ReviewSheet` takes the plan, Apply and the back action as props, so the operations reuse it ("Back" returns to
their sheet). Applying records the change in the history; Revert is a plan of its own ([history.md](history.md)). Quitting with
unsaved changes doesn't ask.
