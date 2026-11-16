# 0010. Rust stores and formats time; the platform's formatter decides the format

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `rust-formats-time-and-dates`);
reference implementation: TimeTracker ADR 0011.

## Context

The app shows when files were modified, how old memory notes are ("stale after 60 days") and when an edit in
the history was applied.

## Decision

Timestamps are UTC milliseconds (`i64`). Age rules (stale memory, history pruning) are Rust. Dates are
formatted by the platform: Rust with the macOS region (`NSDateFormatter`) for absolute dates; the page may use
the built-in `Intl` for relative times that tick ("5 min ago"). No date library in the page and no hand-
written formatting.

- Rejected: moment/date-fns/dayjs.
- Rejected: hand-rolled formatting.
- Rejected: local wall-clock storage.

## Consequences

- Dates read like the rest of the Mac.
- Age thresholds are unit-tested in Rust.
