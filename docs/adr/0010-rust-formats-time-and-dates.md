# 0010. Rust stores and formats time; the platform's formatter decides the format

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `rust-formats-time-and-dates`).
Changed 2026-12-03: dates follow the macOS region through `NSDateFormatter` instead of fixed chrono patterns.

## Context

The app shows when an edit in the history was applied and prunes the history by age; file times are kept as
timestamps.

## Decision

Timestamps are UTC milliseconds (`i64`). Age rules (history pruning, `history::store::MAX_AGE`) are Rust. Rust
formats every date the page shows, in the Mac's time zone, through `time_format`: one function per form
(`date_time`, `date`, `day`, `clock`), each an `NSDateFormatter` template in the macOS region format with English
month names (the region's locale with English as its language, `time_format::english_in`). Tests and other
platforms get one fixed form (`Nov 17, 2026, 14:05`, month first, 24-hour clock), so they do not depend on the
Mac's region. The page may use the built-in `Intl` for relative times that tick ("5 min ago"). No date library
in the page.

- Rejected: moment/date-fns/dayjs.
- Rejected: hand-rolled formatting.
- Rejected: local wall-clock storage.

## Consequences

- Dates read like the rest of the Mac.
- Age thresholds are unit-tested in Rust.
