# Claude Manager design language

The family design language (from the `burrow:app-blueprint` catalog) plus Claude Manager's own windows. The shared
components, their CSS and metric tokens come from Burrow (`@burrow/ui`; Burrow's `docs/ui.md`,
[ADR 0049](adr/0049-shared-code-comes-from-burrow.md)); this page records Claude Manager's values and where it
differs. The Glaze prototype is the owner-approved mockup for the main window: the
main window follows its layout, colors and density (not its pixels), while Settings, menus, overlays and behavior
keep the family language ([ADR 0037](adr/0037-the-main-window-follows-the-prototype.md)).

## Words

One word for each thing, in every label, menu, palette title, toast and these docs:

| Word | Means | Never |
|---|---|---|
| Profile | a Claude Code config folder (`~/.claude` or another `CLAUDE_CONFIG_DIR`) | account, user dir |
| Project | a folder Claude Code runs in | workspace, repo |
| Environment | a profile plus an optional project, with its plugins and managed settings | context, setup |
| Source | where an item comes from: Managed, User, Project, Project (Only You), Plugin | layer, scope |
| Item | one thing Claude Code loads: a context file (CLAUDE.md), rule, skill, agent, command, hook, MCP server, output style, settings file, memory note | entry, asset |
| Type | what kind of item it is; sidebar rows, list groups and Go items use the Title Case plural: Context Files, Memory, Rules, Skills, Agents, Commands, Hooks, MCP Servers, Output Styles, Settings Files (this order everywhere); the detail's kind line the singular (Context file, Memory note); sentences the lower-case plural (context files, MCP servers) | CLAUDE.md files, Memory notes |
| Cost category | where an every-session cost counts, in Claude Code's `/context` words: Claude Code core, Context files (CLAUDE.md files and rules), Memory, Skills & commands, Custom agents, Output style, MCP tools | Skills, Agents, MCP |
| Every session | cost an item adds to every session | baseline, always-on |
| When used | cost an item adds only when Claude uses it | on demand, lazy |
| Session preview | what a new session starts with, in order | context dump |

Costs are estimates and show with ≈ where they appear as totals; no "~".

## Claude Manager's windows

### Main window
- **Toolbar** (unified, ~52px, `shell/Toolbar.tsx`): Back and Forward right after the traffic lights (28px
  arrows that turn off, never go away; over the sidebar's strip while it shows, in the same place while it
  hides), then the project as the window's title: a pop-up button with the name at 17px semibold (menu: Recent
  Projects with the open one checked, then the projects the profile ran Claude Code in, No Project, Open
  Project…, Switch Project…) and the project's path in
  tertiary 12px after it ("Only the profile's items load" without a project); the path truncates first, then the
  name. At the trailing end Launch Claude Code (a 28px icon button that turns off, the reason in its tooltip, while
  `claude` isn't found) and the profile as a smaller pop-up button with a muted "Profile" caption before the
  semibold name (the profiles, the open one checked, then Manage Profiles…, which opens Settings → Profiles).
  Tooltips end with the command's current key.
- **Sidebar**: Environment (overview and insights) and Sessions at the top; below, a segmented
  Sources / Types / Files switch, then All Items (All Locations in Files mode; selected by default; lists
  everything) and the groups of the chosen mode, each with one count in a rounded pill (`--segmented-bg`, 18px,
  tabular figures; items, or every-session cost when sorted by cost). Sources: Managed, Synced, Connectors,
  User titled with its profile ("User (Default)"), Project, Project (Only You), Memory, then a Plugins caption;
  a plugin that is turned off stays listed, its label and icon faint and "off" in its pill. Selecting a group
  (a source, a type or a location) shows its summary in the detail while no row is (`detail/ScopeView.tsx`): the
  kind line (Source, Plugin, Type), its name, what it is ("From your Claude account; read-only", "Your user
  settings in ~/.claude, for every project"), Items, Every session and When used, a plugin's facts (status and
  the settings file that decides, version, marketplace and where it comes from, how it was installed, its
  folder) and the files its items are read from.
  Types: only the types the environment has; a type at 0 stays while the search or Every Session Only empties it,
  or while it is selected. Rows 28px with an 18px icon, a type's icon in its type color (Type colors below); the
  selected row on `--selection-bg`; the switch is three equal segments on `--segmented-bg`. The sidebar keeps its
  width in every mode.
- **Context panel** (`sidebar/CostSummary.tsx`), at the bottom of the sidebar below a hairline, stacked: a 112px
  donut of the every-session cost by category, centered, its center "8.3% / before you type" (the share of the
  window a session gets, from the session logs or Settings; a click opens Sessions on Preview), a "?" at its top right whose
  tooltip explains it; the legend below at full width (20px rows: dot, label, amount; labels never truncate);
  one bar for that window ("1M context … 3.1% used", stacked in the category colors; its label's tooltip says
  where the window comes from); the model line ("Model: claude-opus-5-5 · last session", "Model setting: opus"). Hovering a segment or a legend row focuses the category: its segment grows 3px outward
  into room the ring leaves (nothing else moves), the center shows its amount and label, the other segments, rows
  and bar parts fade. A click on either highlights the category: its legend row takes `--selection-bg` and the
  list fades the rows of the other categories; a second click ends it. The panel keeps its height.
- **List**: a header (`list/ListStrip.tsx`) with the sidebar selection's name at 15px semibold ("All Items",
  "Skills", "All Locations") over its subtitle in tertiary 12px ("9 of 16 load every session · 5.3k tokens", "268
  files"), then four round 28px buttons in fixed slots: New Item… (New File… in Files mode, off without a file or
  folder to start from; a subtle fill), Search, Every Session Only (⌥⌘A) and Sort by Cost; the last three show their
  state by color only. Search (⌘F) opens the field in the titles' place, so nothing beside it moves; Esc or the
  button again clears and closes it, and it stays open while it holds text. Typing asks Rust once it pauses
  (120ms). Below, every item in the selection, grouped by the other dimension under sticky group headers (Sources →
  by type, Types → by source; All Items and Environment list everything by the mode's own; Sessions lists sessions); a
  group note shows only when it adds something (what a source is; the load text several rows share); flat when
  sorted by cost; a tree for CLAUDE.md files, rules and memory notes with their imports. Item and file rows take
  two lines (50px): the type icon, the name at 14px with the slug muted, and below it the second line in tertiary
  12px (why it is grayed first, then its description, an MCP connector's status, a settings file's keys, or how it
  loads; a failed connector in `--warning-text`); on the right the every-session figure with "+x when used" (an agent's "+x in its own
  context") fading in below it on the selected row. Imports and folders take one line (32px). ↑↓ move the selection; letters typed
  while the list has the focus select the next row starting with them; ↵ edits the selected row when it can be edited. The selection survives a mode switch (the
  sidebar selects the group that holds it); another mode or group starts at the top. An empty list says why and
  offers Clear Search / Show All.
- **Files mode**: each location as a folder tree (a folder row folds what is below it, its file count on the
  right). A file row has its load dot in the chevron's slot (● every session, ◌ when used, none for neither), the
  file's role on the second line ("Skill · Every session", "Run by the Stop hook", "Part of skill Release notes ·
  read when the skill needs it", "Not loaded automatically; …"), and on the right its tokens (an item's file) or
  its size ("2.4 KB"). A footer under the list explains the dots.
- **Detail**: a kind line above the title (the type icon, "Agent · Project", then the path with its middle folded,
  `~/…/agents/reviewer.md`, in mono; the path truncates first and shows in full in its tooltip), the item's title
  (editable in place while editing), the slug, its description as a lead paragraph, then the fact row ("29 every
  session · 53 in its own context · ✓ No issues": an agent's when-used cost says "in its own context", a CLAUDE.md
  file's every-session cost "(+42 imported)", the issue count toned by the worst issue, `--danger-text` or
  `--warning-text`, a hint `--text-muted`, its messages in the tooltip; with issues the count is a button for Next
  Issue, ⌘', which scrolls to the issue's row, title, lead or body caption and washes it in the accent) and the load
  reason in muted 12px ("Loads when Claude works with
  src/**", "Only loads when you run /standup", "The first 200 lines load at session start", "Imported by CLAUDE.md").
  A shadowed item's note names the winner as a link that selects it. The property table renders the same in
  reading and editing: frontmatter keys as written in SF Mono (the label in the tooltip), booleans as switches
  (off while reading, live while editing, the same size, state by color), an agent's `color` as a swatch
  (`--swatch-<color>`), what Claude Code assumes for unset fields muted ("Inherits", "All tools", Invocation "Claude
  or you" / "Only you, with /name"). Above the body a caption, "INSTRUCTIONS" for skills, agents and commands, else
  "CONTENT", with the body's tokens on the right; then the body as rendered Markdown with foldable headings (the
  chevron in the left gutter on hover, so the text never moves); settings files, MCP servers and hooks as readable
  rows with secret values masked; a skill's files (each selects its row in Files mode; New File in this skill… opens
  the New File sheet on its folder and turns off for a read-only skill); imports below. Show Source switches to the
  raw file. The detail strip's slot order is Outline (a menu of the headings), Show Source (a toggle, state by
  color), Show History, Reveal in Finder, then a text Edit button in the trailing 132px slot that turns into Cancel ·
  Save in the same slot; each keeps its slot and only turns off. A row's right-click menu offers the same reading
  actions, and Go to Winning Item on a shadowed row.
- **Editing**: Edit (⌘E) turns the detail into the editor: the title is a field in place, the description the
  lead, the property table keeps its rows with a control in each value (lists as tokens, fields the schema
  doesn't know as they read), the body a monospaced source editor on `--field-bg` with Markdown syntax colors,
  every character visible (no live rendering), that grows with its text so the pane scrolls; ⌘F finds in the
  body while it has the focus, Tab moves on; Rust's
  error in red under its field, then its warnings (`--warning-text`) and hints (`--text-tertiary`), fading in like
  an error line and never blocking Save; broken references in the body underlined wavy in the same colors; Next
  Issue (⌘') focuses the field or selects the range; and the cost change in the head. Cancel asks when there are changes; so do
  selecting another row, another profile or project, and closing the window. Save (⌘S) and Show Changes (⇧⌘D)
  open the plan review: a wide sheet with the whole file as a diff (`--diff-removed-bg`, `--diff-added-bg`),
  Inline / Side by Side (remembered), opened at the first change, the cost change in the footer, Back to Editor
  (Esc) · Apply (⌘↩); after Apply the editor stays open on the saved file. New Item, Duplicate, Move, Rename and Convert to Skill are sheets that end in
  the same review.
- **Environment** (detail): the environment's name in the kind line, "Environment" as the title, the lead "What
  every new session starts with", the profile and project paths, three tiles (Every session, When used, Items), a
  meter for the window a session gets, "Worth a look" (one tinted row per insight: tone icon, text, the rows
  it is about; the problems among them), the tables By source (Claude Code core first) and By type (Name, Items,
  Every session, When used; `—` where a figure doesn't apply, a plugin that is off faint; a click on a name selects
  that sidebar group, whose summary the detail then shows), the breakdown, whose categories unfold into their
  items, and a footnote that the figures are estimates. A click on a row selects it in the list.
- **Sessions** (list pane): "Sessions" with "N past sessions" (its tooltip how long Claude Code keeps logs), then
  Preview pinned first and always there, then "Past sessions" with the open project's sessions newest first (title,
  "Today, 14:02 · 34 min · model · Compacted once · branch", "27k → 236k" as the figure); ↑/↓ move between them.
  While a past session is selected the context panel shows that session (its measured start as the donut, its
  model and window); anything else, Preview included, shows the environment's.
- **Session** (detail of a past session): kind "Session", the title and when; Resume in Claude Code (`claude
  --resume`) and Export…; a facts table (Model, Context, Prompts, Compactions, Branch, Kept until); "Session start"
  with the measured start by category; "Conversation" as turns with a Story / Steps / Full switch: prompts as
  tinted bubbles on the right, then one muted activity line ("Read 6 files · edited 2 files · ran 3 commands ·
  4 min 12 s"), then Claude's closing answer as text. Story folds the steps behind the activity line (a click
  unfolds that turn); Steps shows Claude's in-between text muted and each tool call as one line (MCP as
  `server › tool`); Full adds a click on a tool call that shows what came back. Compactions are a divider.
- **Export Session** (sheet): Format (Markdown, HTML, SVG, PNG), Detail (Story, Steps, Full; starts at the
  reader's), Turns (first and last, and a checkbox per turn in the range), Leave out (home folder as `~`, email
  addresses and tokens, tool results; all on). The preview on the right shows exactly what is saved: the Markdown
  as text, the other formats as the console card, with a note when an image can't take the range. Footer: the
  file name, Cancel, Copy (Markdown only; keeps its slot) and Save… (the save panel).
- **Preview** (detail of Sessions → Preview): the total with the window shares and the delta, the sources as switches (filled
  when on, outlined when off, the same size; a plugin that is turned off dashed, off until the preview turns it on;
  Reset Preview keeps its slot), then the blocks in session order (a fold chevron in a fixed slot, a category
  dot, title, amount, where it comes from) with the text the session gets: monospaced and wrapped, an imported file
  as a box in place of its `@path` (its link and amount on top), the memory index's left-out lines and an
  oversized skill listing as a note; "Added at session start" closes it. The Preview menu and the
  palette switch the same sources ("Include <source>", Reset Preview).
- **Status bar** ([ADR 0038](adr/0038-the-status-bar-shows-the-selection-and-key-hints.md), `shell/StatusBar.tsx`): on the left, one line about the shown
  row, else the sidebar's page or group, worded in Rust (`list::summary`): "Code reviewer · 29 tokens every session
  · +53 in its own context" (agents; "+x when used" for the others), "CLAUDE.md · 51 tokens (+31 imported) · every
  session", "architecture.md · 31 tokens · imported by CLAUDE.md", a file "CLAUDE.md · Project · 82 tokens every
  session", a group "Project · 117 tokens every session · 5 items", "Environment · 17k tokens every session, incl.
  16k for Claude Code itself". On the right the environment's total, "≈ 17k tokens every session · 8.3% of context"
  (the share of the window the model most likely gets: 1M for a `[1m]` model, else 200k), the change while
  previewing (`≈ 18k → 12k tokens every session (−6k) in preview`), the warning tone (`--warning-text`) above
  Settings → Claude Code → Warn above (30k by default); then the key hints as key caps with their current keys (⌘P Go to, ⌘F Search, ⌘K Commands, ⇧⌘K
  Shortcuts; a hint without a key goes away). As the window narrows the hints fold away from the end (by window
  width only, `shell.css`), then the summary truncates.
- **Type colors** (`lib/icons.tsx`, `styles/icons.css`): `GlyphIcon` draws an item type's icon in its
  `--type-<type>` token, the hue of its cost category in the donut: context files and rules blue, memory notes
  yellow, skills and commands purple, agents green, output styles orange, MCP servers magenta. Hooks and settings
  files cost nothing in context and stay neutral, as do source, folder and file icons. They show in sidebar rows,
  list rows (a dimmed row dims its icon), the detail's kind line, the editor and the palette's `@` rows.
- **States that don't load**: a row is dimmed with the reason first in its second line: shadowed, waiting for
  approval, not the chosen style, and, with no figure (Claude Code doesn't start it at all), a connector that
  isn't connected ("Not loaded until you sign in with /mcp in Claude Code", "Not loaded: Claude Code couldn't
  connect", "Not loaded yet: still connecting…"), one turned off for the project in `/mcp` and an item of a
  plugin that is off. A hook on a context event (SessionStart, UserPromptSubmit, PostToolUse, SubagentStart)
  shows `varies` as its figure; its detail says "Adds its output to the context".

- **Metrics** (`src/styles/shell.css`): body text 14px in the main window ([ADR 0037](adr/0037-the-main-window-follows-the-prototype.md); Settings, menus,
  sheets and the palette keep 13px); sidebar 248px on `--window-bg`, the traffic lights in its 52px top strip;
  toolbar 52px above the content panel; the panel inset (12px radius, `--shadow-panel`, 8px from the window edge)
  with the list 420px and the detail at least 420px, each under a 52px strip; status bar 32px below the panel.
  The sidebar (200–360px) and the list (300–640px, never leaving the detail under 420px) resize by dragging their
  trailing edge (a 6px hit area, `col-resize`); a double-click puts the default back; the widths are kept in
  `ui.json` through Rust (`pane_layout`, `set_pane_widths`). A narrowed window takes the room from the list. Under the Default appearance the panel runs to the window's right edge (only its top-left corner
  rounded) and the status bar below it is light, on `--panel-bg` under a hairline. Hiding the sidebar moves the
  toolbar's content right of the traffic lights and Back and Forward; the rows keep their heights
  (`scripts/dev/e2e.sh`).
- **Accent**: the macOS accent color (`src/styles/accent.css`); the palettes' own accent stands in for the
  contrast tests.

### Settings window
Pages, under two captions ([ADR 0034](adr/0034-settings-is-its-own-window.md)): App (Claude Code, Profiles, Appearance, Shortcuts) and System
(Status, Privacy & Data, About); there is no General page, Claude Code holds the app's own settings. 880×720 (min 760×560), page list 190px; the current page is
filled with `--settings-fill-strong` (no accent choice). Appearance offers Default / Automatic / Light / Dark as
miniature windows ([ADR 0040](adr/0040-default-appearance-dark-chrome-light-content.md)); Default, the setting of a new install, draws the main window's
chrome (toolbar strip, sidebar with the cost summary) dark beside the light content panel and status bar. Claude Code offers the terminal app as a segmented control (apps that aren't installed are
off), the core share and Warn above (the every-session total above which the status bar and the overview turn
amber, 30k by default) as number fields, and Context window as a segmented single choice (200k, 1M; used when no recent session shows the window). Profiles lists every profile with its folder and where it was
found (Claude Code's own folder, next to ~/.claude, from `CLAUDE_CONFIG_DIR`, added here, opened before), Remove
for the ones added here or opened before, and Add Folder… (the native folder panel; a folder already listed or
missing is refused with a toast).

### Command palette
⌘K (View → Command Palette…, `page:palette.open`): the enabled menu items under their menus while empty, best
match first while typing; then `Settings: <page>` rows that also match their rows' titles. `>` narrows to the
menu items. The active row uses `--palette-highlight`. `@` (Go to Item…, ⌘P) lists the items: icon, name, slug muted,
type · source at the right, recently opened first; choosing one selects it in the current mode. `:` (Switch
Project…, ⌃⌘P) lists the recent projects with a check on the open one (every row keeps the check's slot), then No
Project and Open Project.

### Glossary
Terms are explained in the tooltips of the labels that use them ([ADR 0029](adr/0029-one-tooltip-host-per-window.md)), from Rust's glossary
([navigation.md](navigation.md#glossary)): Environment and Sessions in the sidebar, the sources (Sources and Files
mode), Every session / When used / Model tiles, the context-window meters and bars, the context panel's "?" and model
line, Claude Code core in the legend, the
estimate in the status bar, Imports and Applies to in the detail.

## Family principles
- Calm and Mac-like: Settings and every overlay look like the Mac apps beside it (`native-look`); the main
  window follows the approved prototype (ADR 0037). The window opens at once; nothing animates for show.
- Fully keyboard-usable: every action is a command with a menu item, a palette entry and a rebindable
  shortcut (`keyboard-first`).
- One word for each thing, in every label, menu item, palette title, toast and the docs; accessible names
  follow the visible labels.
- Demo data in every picture.
- Stable controls (below).
- All configuration lives in Settings.

## Stable controls
- A click never changes what is under the cursor; a toggle toggles back; only closing an overlay or
  navigating away may replace what was clicked.
- Lists don't re-sort while in use; a removed or ticked row keeps its place (grayed) until the page is left
  or the pointer leaves.
- Controls keep their size: state shows by color and outline, never an added icon or text; buttons that
  only sometimes apply keep their slot, invisible.
- Nothing jumps, things move: fade in, glide (`useGlide`, `useListGlide`), animate height
  (`useHeightGlide`). A window resize may move things at once.
- Folding into "…" follows the window width only.
- Sheet buttons have the regular control height (`--control-h`). Push buttons show no hover; the default action is
  the only filled one, a destructive one is red text.
- Hovering never moves anything: hover changes color only, never layout, scroll position or order. One
  variation: the overview's ring segment grows 3px outward on hover, into room the ring leaves free, so nothing
  beside it moves; the growth points at the category the center then names.
- Stable in time too: a view of one entity is keyed by it, so a draft, a scroll position or an open editor
  never shows under another entity; the previous search's results stay while the next load; an error leaves
  with the thing it was about; a selection leaves with its rows.
- One action, one run: a double click, a held key or the same action from button, key and palette writes once.
- Before finishing a UI change: click every new or changed control twice and run `scripts/dev/e2e.sh`.

## Text and controls never wrap
Buttons, tabs, chips, column headers and table cells stay on one line; long text truncates with an ellipsis
(which shows its full text in a tooltip). When space runs out the flexible element shrinks, never a button.
Only descriptions, bodies and empty-state text wrap.

## Type and metrics
- System font (SF Pro), SF Mono only for machine text, no bundled fonts, tabular figures for numbers.
- Baseline scale 13 (controls, body) / 11 (meta) / 15 (section) / 17+ (titles); an app with a mockup may
  use a 14px body. Text size Small/Medium/Large with ⌘= / ⌘- / ⌘0 where reading matters.
- 8px grid, 20px margins. Radii: 6 (chips, row hover), 7 (pills, small buttons, menu rows), 8 (sidebar rows,
  toolbar buttons), 10–12 (groups, panels, popovers), 16 (palette), 50% (dots, avatars).
- Unified toolbar ~50–52px with 22–30px controls; traffic lights native inside the sidebar's top strip
  (`trafficLightPosition`); every empty strip drags the window.

## Tokens
Palettes define the same token set (`color-palettes`); groups: Surfaces (`--window-bg`, `--panel-bg`,
`--fill-subtle`, `--fill-hover`, `--segmented-bg`, `--scrim`), Text (`--text`, `--text-secondary`,
`--text-tertiary`, `--text-muted`, `--text-faint`, `--danger-text`, `--text-on-accent`, `--link`), Lines
(`--border`, `--border-strong`, `--hairline`), Accent (`--accent`, `--selection-*`, `--button-primary-*`,
`--focus-ring`), Messages (`--banner-{info,warn,error}-*`, `--warning-text`), Charts (`--chart-*`: one per cost category in donut
order, the core neutral), Types (`--type-<type>`: one per item type with a cost category, the category's chart
hue), Shadows (`--shadow-{panel,popover,raised}`),
Hover (`--hover-bg`, `--row-hover-bg`), Settings (`--settings-*`), Tooltip (`--tooltip-bg`), Signature hue (`--app-hue`,
Apple's pink, catalog `app-identity`; `--sidebar-bg` and `--settings-nav-bg` take its hue at `--window-bg`'s OKLCH
lightness, with 6% of its chroma in Light and 12% in Dark, for the window frame, the status bar and the Settings page list; nothing else takes it,
[ADR 0050](adr/0050-a-pink-signature-hue-tints-the-sidebar.md)). Each palette defines
every token of Burrow's contract (`PALETTE_TOKENS`, checked by `colors.test.ts`); Burrow's metrics
(`--radius-*`, `--menu-*`, `--palette-*`, `--settings-*` sizes) come from `@burrow/ui/styles/metrics.css`, and
`src/styles/metrics.css` overrides the base text size, the sheet width and the toasts' inset. The text
contrast checks: 4.5:1 body, 3:1 meta and large text, 3:1 for tinted icons on every background they sit on.

`light.css` and `dark.css` in `src/styles/palettes/` define the same tokens; `chrome.css` changes only the dark
chrome's surfaces and selection. `lib/theme.ts` sets `data-scheme` (the content's palette) and `data-chrome` (the
chrome's) on `<html>`: Default is light content with a dark chrome, Automatic, Light and Dark use one palette for
both. When the two differ, `dark.css` and then `chrome.css` apply to `.shell` and `light.css` applies again to
`.content-panel` and `.status-bar` (the content side, as the prototype draws it); `accent.css` keeps the accent
text in each part's range.

| Hue | Light | Dark and chrome | Categories and types |
|---|---|---|---|
| blue | `#007aff` | `#0a84ff` | Context files: context files, rules |
| yellow | `#9c8000` | `#ffd60a` | Memory: memory notes |
| purple | `#af52de` | `#bf5af2` | Skills & commands: skills, commands |
| green | `#248a3d` | `#30d158` | Custom agents: agents |
| orange | `#cf5f00` | `#ff9f0a` | Output style: output styles |
| magenta | `#d63384` | `#ff4fa3` | MCP tools: MCP servers |
| grey | `#8e8e96` | `#7a7a82` | Claude Code core |

The light hues are Apple's system colors made darker until they reach 3:1 on the window, the panel and the
selection; the dark ones are Apple's dark-mode system colors.

| Chrome surface | Value |
|---|---|
| `--window-bg` (toolbar strip, sidebar) | `#1e1e1e` |
| `--fill-hover`, `--segmented-bg`, `--hover-bg` | `#333333`, `#2c2c2c`, `#2f2f2f` |
| `--selection-bg` | the accent at 30% over `--window-bg` |

## Motion
Burrow's tokens (`@burrow/ui/styles/motion.css`) and hooks: `--motion-fast` 120ms (hover, press), `--motion-base` 150ms (fades, chevrons, toggles, popover exit),
`--motion-slow` 200ms (expand/collapse, popover entry), `--ease-out`, `--ease-in-out`; no literal durations
elsewhere; `prefers-reduced-motion` makes movement instant and fades short. Popovers rise in and fade out
(`usePresence`, inert while leaving). A view switch is instant. Expand/collapse: height
animates, rows fade, what's below glides (`useGlide`).

## Scrollbars
None are styled; every scroll box has `.scroller` (`isolation: isolate`) and starts below its title row;
menus and modals portal to `<body>` (`overlay-scrollbars`). No other selector sets `overflow: auto` or
`scroll`: a sideways strip adds `.scroller--x`, one without a bar `.scroller--bare`; `scrollRules.test.ts`
checks with Burrow's `scrollRuleProblems`.

## Menus (`menus-in-the-page`)
Burrow's menu (`MenuHost`, `openMenu`, `openContextMenu`, `PopUpButton`): `--radius-lg`, `--border`,
`--shadow-popover`, 6px padding; rows `--menu-row-h` (26px), `--radius-sm`, 13px text; optional 18px icon, hint or
key (muted), check or ›; the highlighted row `--menu-highlight` (the accent) with `--menu-highlight-text`,
disabled `--text-muted`, destructive `--danger-text`; caps caption; hairline between groups. Opens at the mouse or under its button, flips, then
shifts inside the window. Closes on Esc, outside press, scroll, blur, resize or a choice; focus returns; a
second press on the button closes. Keys: ↑↓ wrapping, Home/End, ↩/Space, letters jump, →/← submenus;
command keys are off while a menu has focus. Long lists get a search field. ARIA `menu`/`menuitem`/
`menuitemradio`/`menuitemcheckbox`.

## Tooltips (`tooltip-host`)
One host per window; `title` becomes `data-tooltip` (icon-only controls keep `aria-label`); 450ms, instant
within 600ms, on focus; below or above, ≤420px, line breaks kept; ends with the current binding
("Only mine (⇧⌘M)").

## Overlays inside a window
Toasts bottom right, self-dismissing (success 2.5s, info 4s, error 8s, with an action 10s), repeats count up
(×3), and the time runs only while the window shows and
the pointer is off the toast; errors read "Something went wrong" with Details. Sheets (`Modal`) over `--scrim` take Esc first,
trap Tab and return focus; a press on the scrim leaves them open (Burrow's `Modal` default), so a draft or a plan is never lost by a stray click. Anything that loses the owner's setup asks first in a
`ConfirmSheet` that names what goes and what stays; Cancel and Esc keep it. The content never blanks: it
keeps the previous view until the next is loaded; a skeleton only at launch, after 250ms. Empty states (Burrow's
`EmptyState`) say why in few words and offer one button per narrowing to clear it; a view that failed to load shows
an `InlineAlert` in its place. Reverting a remote write says
"Change back to …", not "Undo".

## Command palette (`palette-runs-the-menus`)
⌘K, Burrow's `Palette`; panel `--palette-width` (640px), `--palette-radius` (16px), `--shadow-popover`,
`--palette-top` (110px) from the top, over `--scrim`; input row `--palette-input-h` (56px) with a
`--palette-input-fs` (17px) field; rows `--palette-row-h` (36px), the active one `--palette-highlight`
(`--fill-hover`); footer `--palette-footer-h` (38px); prefixes shown as footer buttons; recent searches; rows show the current key and a check for
checked options at the row's end beside its icon; ↑↓ wrap, ↩ runs, Esc closes. "No results" shows only for a
typed query.

## Settings (`settings-window`)
Own window in System Settings layout: 190px page list on `--settings-chrome` with drag strip and search;
page title in the strip, an optional one-line intro below it; groups (13px semibold heading 16px in, inset
`--settings-fill-quiet`, 12px radius, 16px side padding, 24px apart) of rows (label and description left,
control right, hairlines). No headline repeats the one above it. The current page is filled with the accent
in apps with an accent choice, else `--settings-fill-strong`. The search lists matching pages and rows, a row
hit as two lines (the page, then the row's title); a hit opens its page scrolled to the row and washes it in
the accent once. Controls: TextField, NumberField, DraftField with Rust's field error in red below,
Segmented, switches; destructive buttons ask in an alertdialog sheet. With another window in front,
switches, primary buttons and the list turn gray (`window-blurred`). Generic pages: Appearance (Default, Automatic, Light,
Dark; the accent follows macOS), Shortcuts (rows grouped by where the key works, a filter on top
that never reorders, Reset and Remove in fixed slots; a key another command holds asks "Reassign?" naming who
loses it, a key that can't be used says why on the row; while a key is recorded the menu bar's keys rest), Status (values only, an icon only for ok, warning and error; a click copies
a value with a toast, and a clipboard icon shows on hover where the tone icon was), About (version, Show Data
Folder, Open Log Folder), Privacy & Data.

## Keys
App actions are Rust commands; page keys live in the page registry, reached from menus as `page:<id>`. Menus
in Mac order (App, File, Edit, View, Go, List, Preview, Item, Window, Help); View holds window appearance only, Go moves
between modes and types, List holds the list toolbar's actions, Preview the session preview's sources as check items
and Reset Preview, Item the selected row's reading actions; Help holds Keyboard Shortcuts… (⇧⌘K, Settings → Shortcuts), Open Log Folder and Show Data Folder. Bare keys
never fire in text fields (only ⌘/⌃ combinations and Esc); plain letters stay off menu items; one binding per
command. The owner's key for a command always wins: one a menu item can't carry is not replaced by the
default, the item shows it after its label. While a palette, sheet or menu is open the window's own keys
rest; a held key never repeats an action that writes; Return that confirms composed text (IME) is not a
command; Esc closes the topmost overlay only.

## Palette checks
`colors.test.ts` keeps literals in palettes and token sets equal; `contrast.test.ts` enforces the contrast
targets; `scripts/dev/screenshot-looks.sh` captures each look (Default, Light, Dark) for review.
