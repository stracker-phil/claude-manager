# 0010. Rust stores and formats time; the platform's formatter decides the format

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `rust-formats-time-and-dates`).

## Context

The app shows when an edit in the history was applied and prunes the history by age; file times are kept as
timestamps.

## Decision

Timestamps are UTC milliseconds (`i64`). Age rules (history pruning, `history::store::MAX_AGE`) are Rust. Rust
formats every date the page shows (`history::view::format_time`, in the Mac's time zone); the family's form is the
macOS region format (`NSDateFormatter`), which the app does not use yet. The page may use the built-in `Intl` for
relative times that tick ("5 min ago"). No date library in the page.

- Rejected: moment/date-fns/dayjs.
- Rejected: hand-rolled formatting.
- Rejected: local wall-clock storage.

## Consequences

- Dates read like the rest of the Mac.
- Age thresholds are unit-tested in Rust.
