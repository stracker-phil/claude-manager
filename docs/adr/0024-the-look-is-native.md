# 0024. The look is native

## Status

Accepted (2026-11-16). Superseded by [0037](0037-the-main-window-follows-the-prototype.md). Inherited from the family catalog (app-blueprint: `native-look`); reference
implementation: Taskboard ADR 0010.

## Context

The prototype used Glaze's design system with an always-dark header and sidebar. It is a mockup of the
features, not an approved design.

## Decision

The app looks like the Mac apps beside it: SF Pro at macOS text styles, tabular figures, SF Mono only for
machine text (paths, frontmatter keys, source view), neutral greys, inset groups, an overlay title bar where
empty chrome drags the window, AppKit control metrics, the accent only on interactive things. The main window
is a three-pane layout: sidebar (environment, session preview, Sources / Types / Files) | list | detail, with
the project and profile as pop-up buttons in the unified toolbar. Details in `docs/ux.md`.

- Rejected: the prototype's dark header and sidebar.
- Rejected: cards with borders, filled web buttons, chips.
- Rejected: following the prototype in pixels (no owner-approved mockup).

## Consequences

- The window sits naturally beside Terminal and System Settings.
- Layout details are decided step by step in `docs/ux.md`.
