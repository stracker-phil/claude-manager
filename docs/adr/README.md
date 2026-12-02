# Architecture decision records

Why Claude Manager is built the way it is. One record per decision, in Nygard format, at most one page.

- One record per decision, always the current one. When a decision changes or gains an exception, update its
  record: the old choice moves to Rejected with the reason it was left, and Status gains a dated line saying
  what changed. The number stays; the title follows the decision. A new record is only for a new topic.
  Existing supersede chains fold into one record when their decision next changes. New records start from
  [0000-template.md](0000-template.md).
- Status is dated. The Decision names the alternatives it rejected.
- Records taken from the family catalog (the `burrow` plugin's `app-blueprint` skill) say so under Status, with the slug and the
  sibling record that implements it; they state the decision as it holds for Claude Manager. The sibling record is
  a reference for the decision, not a source of code: shared code comes from Burrow by tag ([ADR 0049](0049-shared-code-comes-from-burrow.md)).

| ADR | Decision | Status |
|---|---|---|
| [0001](0001-rust-owns-the-logic.md) | Every rule lives in Rust; the page asks, renders and forwards intent | Accepted (2026-11-16) |
| [0002](0002-ipc-goes-through-the-api-files.md) | IPC goes through the api files only | Accepted (2026-11-16) |
| [0003](0003-errors-are-kinds-not-messages.md) | Errors cross the boundary as kinds, not messages | Accepted (2026-11-16) |
| [0004](0004-ipc-types-are-generated-from-rust.md) | IPC types are generated from Rust | Accepted (2026-11-16) |
| [0005](0005-panics-unwind.md) | Panics unwind, so a bug fails one command | Accepted (2026-11-16) |
| [0006](0006-small-feature-modules.md) | Code is organised in small feature modules | Accepted (2026-11-16) |
| [0007](0007-one-write-path-for-app-data-and-claude-code-files.md) | App data and Claude Code's files each have exactly one write path | Accepted (2026-11-16) |
| [0008](0008-commands-live-in-rust.md) | Commands live in a Rust bus | Accepted (2026-11-16) |
| [0009](0009-the-cli-asks-the-running-app.md) | The CLI is the app binary and asks the running app | Accepted (2026-11-16) |
| [0010](0010-rust-formats-time-and-dates.md) | Rust stores and formats time; the platform's formatter decides the format | Accepted (2026-11-16) |
| [0011](0011-launcher-opens-projects-through-the-cli.md) | Siblings reach Claude Manager only through its CLI; what they read is a contract | Accepted (2026-11-16) |
| [0012](0012-json-files-only-no-database.md) | App data is JSON files; Claude Code's files stay where they are | Accepted (2026-11-16) |
| [0013](0013-json-stores-repair-themselves-on-load.md) | JSON stores repair themselves on load | Accepted (2026-11-16) |
| [0014](0014-page-reads-go-through-tanstack-query.md) | Page reads go through TanStack Query; file changes invalidate them | Accepted (2026-11-16) |
| [0015](0015-edits-are-planned-reviewed-and-applied-by-id.md) | Edits are planned in Rust, reviewed as a diff and applied by id | Accepted (2026-11-16) |
| [0016](0016-claude-manager-has-no-network-code.md) | Claude Manager has no network code | Accepted (2026-11-16) |
| [0017](0017-hardened-runtime-strict-csp-and-no-navigation.md) | Hardened runtime, strict CSP and no navigation | Accepted (2026-11-16) |
| [0018](0018-outside-content-is-rendered-from-structured-data.md) | Outside content is rendered from structured data and acted on only by id | Accepted (2026-11-16) |
| [0019](0019-builds-are-signed-with-an-apple-development-certificate.md) | Builds are signed with an Apple Development certificate | Accepted (2026-11-16) |
| [0020](0020-every-release-build-gets-a-new-version.md) | Every release build gets a new version | Accepted (2026-11-16) |
| [0021](0021-test-doubles-compile-only-behind-test-util.md) | Test doubles compile only behind test-util | Accepted (2026-11-16) |
| [0022](0022-the-debug-build-is-a-separate-app-on-demo-data.md) | The debug build is a separate app on demo data | Accepted (2026-11-16) |
| [0023](0023-debug-builds-carry-hooks-for-driving-the-app.md) | Debug builds carry hooks for driving the app | Accepted (2026-11-16) |
| [0024](0024-the-look-is-native.md) | The look is native | Superseded by 0037 |
| [0025](0025-every-color-is-a-palette-token.md) | Every color is a palette token | Accepted (2026-11-16) |
| [0026](0026-automatic-light-or-dark-with-one-palette-each.md) | Automatic, Light or Dark with one palette each | Superseded by 0039 |
| [0027](0027-native-overlay-scrollbars.md) | Scrollbars are native overlay bars | Accepted (2026-11-16) |
| [0028](0028-motion-tokens-and-stable-controls.md) | Motion tokens and stable controls | Accepted (2026-11-16) |
| [0029](0029-one-tooltip-host-per-window.md) | One tooltip host per window | Accepted (2026-11-16) |
| [0030](0030-menus-are-drawn-in-the-page.md) | Context menus and pop-up buttons are drawn in the page | Accepted (2026-11-16) |
| [0031](0031-the-palette-runs-the-menus.md) | The command palette runs the menus | Accepted (2026-11-16) |
| [0032](0032-the-menu-bar-is-updated-in-place.md) | The menu bar is updated in place | Accepted (2026-11-16) |
| [0033](0033-keyboard-first.md) | Every action is reachable from the keyboard | Accepted (2026-11-16) |
| [0034](0034-settings-is-its-own-window.md) | Settings is its own window with a search over every row | Accepted (2026-11-16) |
| [0035](0035-a-dock-app-that-keeps-running.md) | A Dock app that keeps running when its window closes | Accepted (2026-11-16) |
| [0036](0036-a-status-bar-for-environment-facts.md) | A status bar for environment facts | Superseded by 0038 |
| [0037](0037-the-main-window-follows-the-prototype.md) | The main window follows the prototype | Accepted (2026-11-17) |
| [0038](0038-the-status-bar-shows-the-selection-and-key-hints.md) | The status bar shows the selection and key hints | Accepted (2026-11-17) |
| [0039](0039-default-appearance-dark-chrome-light-content.md) | Default appearance: dark chrome, light content | Accepted (2026-11-17) |
| [0040](0040-the-status-bar-belongs-to-the-content.md) | Under Default the status bar belongs to the content | Accepted (2026-11-17) |
| [0041](0041-debug-screenshots-are-taken-inside-the-app.md) | Debug screenshots are taken inside the app | Accepted (2026-11-17) |
| [0042](0042-the-demo-world-lives-under-its-home.md) | The demo world lives under its home | Accepted (2026-11-18) |
| [0043](0043-session-logs-measure-what-sessions-really-use.md) | Session logs measure what sessions really use | Accepted (2026-11-18) |
| [0044](0044-session-exports-are-written-where-the-owner-chooses.md) | Session exports are written where the owner chooses | Accepted (2026-11-19) |
| [0045](0045-exported-pages-fold-long-text-and-color-code-when-written.md) | Exported pages fold long text and color code when they are written | Accepted (2026-11-20) |
| [0046](0046-exported-folds-close-again-and-tables-render.md) | Exported folds close again, and tables render as tables | Accepted (2026-11-20) |
| [0047](0047-removed-items-go-to-the-trash.md) | Removed items go to the Trash, and entries are cut out as text | Accepted (2026-12-01) |
| [0048](0048-uninstalling-a-plugin-is-a-plan.md) | Uninstalling a plugin is a plan | Accepted (2026-12-01) |
| [0049](0049-shared-code-comes-from-burrow.md) | Shared code comes from Burrow by tag, never as a copy | Accepted (2026-12-03) |
