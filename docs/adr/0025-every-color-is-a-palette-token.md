# 0025. Every color is a palette token

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `color-palettes`); reference
implementation: Taskboard ADR 0007.

## Context

Item types and cost categories carry colors (the donut, tinted type icons), and the app has a light and a dark
look.

## Decision

Every color is a CSS custom property in `src/styles/palettes/`; palettes define the same tokens; everything
else uses `var()`, `color-mix()` or relative OKLCH. Item-type and cost colors are named Apple system hues.
`src/styles/colors.test.ts` fails on a stray literal or a missing token, `contrast.test.ts` on text below
4.5:1 (body) or 3:1 (meta and large text).

- Rejected: Tailwind color classes.
- Rejected: free hex per component.

## Consequences

- A missing dark value fails a test.
- A new type color is a token in every palette.
