# 0039. Default appearance: dark chrome, light content

## Status

Accepted (2026-11-17). Supersedes [0026](0026-automatic-light-or-dark-with-one-palette-each.md). Takes the family
catalog's `appearance` option for a dark sidebar beside light content; sibling record: Daybook ADR 0010.

## Context

The approved prototype (ADR 0037) draws the header and the sidebar dark and the list and detail light, in every
macOS mode. ADR 0026 offered Automatic, Light and Dark, one palette each, and rejected the dark sidebar.

## Decision

`settings.appearance` is `default | system | light | dark`, shown as Default, Automatic, Light and Dark; Default
is the setting of a new install. Default paints the main window's chrome (the toolbar strip, the sidebar with
the cost summary, the status bar: everything on `--window-bg`) from `dark.css` with the chrome's own surfaces from
`palettes/chrome.css`, and the content panel (list and detail) from `light.css`; Settings, menus, the palette and sheets stay
light. Automatic follows macOS; Light and Dark paint the whole window from one palette. `src/lib/theme.ts` sets
`data-scheme` (the content's palette) and `data-chrome` (the chrome's) on `<html>`; Settings → Appearance shows
each option as a miniature window. A saved `system`, `light` or `dark` keeps working; an unknown value loads as
Default. The window's native appearance is left to macOS: the traffic lights stay legible on the dark chrome in
both macOS modes. No accent choice; the system accent applies.

- Rejected: Default following macOS (dark content in dark mode); the prototype keeps the content light.
- Rejected: a scheme per macOS mode (Daybook's form); four options cover what the owner asked for.
- Rejected: a full copy of `dark.css` for the chrome; only its surfaces and selection differ.

## Consequences

- Two full palettes to keep in step, enforced by the token tests; the chrome may change only tokens they define;
  tinted icons are checked on every background
  they sit on, the dark chrome included.
- Existing installs keep their saved appearance; only new ones start on Default.
