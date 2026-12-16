# 0050. A pink signature hue tints the sidebar and the Settings page list

## Status

Accepted (2026-12-15). Inherited from the family catalog (app-blueprint: `app-identity`). The hue was chosen on the
owner's behalf during the Burrow 0.12.0 upgrade; the tint keeps the surface's lightness since 2026-12-16.

## Context

The family's apps share one layout and a dark sidebar, so they looked alike at first glance. The catalog gives each
app a signature hue close to its Dock icon. Claude Manager's icon is red, which no free hue matches; the main window
follows the prototype (ADR 0037), whose sidebar is a neutral dark.

## Decision

`--app-hue` is Apple's pink (`#FF2D55`, Dark `#FF375F`) in `src/styles/palettes/light.css` and `dark.css`.
`--sidebar-bg` is `oklch(from var(--app-hue) <L> calc(c * p) h)`: the OKLCH lightness of the `--window-bg` it
replaces, with 6% of the hue's chroma in Light and 12% in Dark and in the Default appearance's dark chrome
(`chrome.css`); the window frame (`.shell`: sidebar and toolbar strip) and the status bar under the content
take it, and `--settings-nav-bg` (the Settings page list) is `--sidebar-bg`. Nothing else takes the hue: the accent
stays the owner's choice, chart and type hues stay data.

- Rejected: red, the icon's own colour (not a free family hue, and too close to the error tone).
- Rejected: indigo, cyan, green or mint (further from the icon).
- Rejected: `color-mix` of `--window-bg` and the hue (until 2026-12-16): it lifted the dark sidebar's lightness.
- Rejected: keeping the prototype's neutral sidebar (the catalog's identity rule applies; the tint is slight).

## Consequences

The contrast checks run on the tinted surfaces (`contrast.test.ts`). The hue is the owner's to change: one token per
palette.
