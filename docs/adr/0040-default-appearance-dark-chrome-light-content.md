# 0040. Default appearance: dark chrome, light content

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `appearance`), taking its option for a
dark sidebar beside light content. Changed 2026-11-17: Default (dark chrome, light content) joins Automatic, Light
and Dark and is the setting of a new install (ADR 0037). Changed 2026-11-17: under Default the status bar belongs
to the light content. Changed 2026-12-03: the earlier records of this decision are folded into this one.

## Context

The app first offered Automatic, Light and Dark, one palette each for the whole window. The approved prototype (ADR
0037) draws the header and the sidebar dark and the list, the detail and the status bar light, in every macOS mode;
the status bar speaks about the selection (ADR 0038), so it belongs with the content.

## Decision

`settings.appearance` is `default | system | light | dark`, shown as Default, Automatic, Light and Dark; Default is
the setting of a new install, and an unknown saved value loads as Default. `src/lib/theme.ts` hands the setting to
Burrow's `applyAppearance` / `useAppearance`, with Default as a scheme of its own in both macOS modes, set as
`data-scheme` on `<html>`. Under Default the main window's chrome (the toolbar strip and the sidebar with the cost
summary, `:root[data-scheme="default"] .shell`) takes `dark.css` plus the chrome's own surfaces from
`palettes/chrome.css`; the content panel and the status bar take `light.css`. The content panel runs flush to the
window's right and bottom edges with only its top-left corner rounded, and the status bar sits on `--panel-bg`
under a hairline (`src/styles/shell.css`). Settings, menus, the palette and sheets stay light. Automatic follows
macOS; Light and Dark paint the whole window from one palette. Settings → Appearance shows each option as a
miniature window. The window's native appearance is left to macOS. No accent choice; the system accent applies.

- Rejected: Automatic, Light and Dark only (2026-11-16 to 2026-11-17); the approved prototype keeps the chrome dark
  and the content light in every mode.
- Rejected: Default following macOS (dark content in dark mode); the prototype keeps the content light.
- Rejected: a dark status bar under Default; it splits the selection's facts from the content they describe.
- Rejected: a scheme per macOS mode (Daybook's form); four options cover what the owner asked for.
- Rejected: a full copy of `dark.css` for the chrome; only its surfaces and selection differ.

## Consequences

- Two full palettes to keep in step, enforced by the token tests; the chrome may change only tokens they define,
  and tinted icons are checked on every background they sit on, the dark chrome included.
- Existing installs keep their saved appearance; only new ones start on Default.
