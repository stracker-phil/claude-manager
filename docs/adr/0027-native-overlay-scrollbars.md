# 0027. Scrollbars are native overlay bars

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `overlay-scrollbars`); reference
implementation: DataBee ADR 0032.

## Context

The prototype's sticky group headers hid the scrollbar behind them.

## Decision

No `::-webkit-scrollbar` rule and no `scrollbar-gutter`. Every user-scrollable box has `.scroller` (`overflow:
auto; isolation: isolate`) and starts below its title row; sticky group headers sit inside the scroller's
content; menus and modals portal to `<body>`.

- Rejected: styled bars.
- Rejected: JS-faded bars.
- Rejected: a stable gutter.

## Consequences

- Bars appear only while scrolling, as on the Mac.
- An exception needs its own record.
