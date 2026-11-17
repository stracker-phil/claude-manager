# 0026. Automatic, Light or Dark with one palette each

## Status

Accepted (2026-11-16). Superseded by [0039](0039-default-appearance-dark-chrome-light-content.md). Inherited from the family catalog (app-blueprint: `appearance`); reference
implementation: Taskboard ADR 0028.

## Context

The app needs a light and a dark look; it has no sidebar look or accent-driven tints that would need more.

## Decision

`light.css` and `dark.css` cover the whole window; `settings.appearance` is `system | light | dark`;
`src/lib/theme.ts` sets `data-scheme` before the first render and follows macOS on Automatic. No accent
choice; the system accent applies.

- Rejected: one palette per mode plus an accent.
- Rejected: a scheme per macOS mode with a dark sidebar (the prototype's look).
- Rejected: editor schemes.

## Consequences

- Two palettes to keep in step, enforced by the token tests.
- An accent choice later needs a new record.
