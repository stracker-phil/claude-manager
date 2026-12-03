# 0003. Errors cross the boundary as kinds, not messages

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `errors-as-kinds`).

## Context

The prototype threw strings and stripped an IPC prefix from them for toasts; the page could not tell "file changed
on disk" from "name already taken" without parsing English.

## Decision

Every command returns `Result<T, AppError>`; `AppError` (thiserror, `src-tauri/src/error.rs`) serializes to `{
kind, message, field? }`. The kinds are `io`, `invalid` (`InvalidField` adds `field`), `not_found`, `conflict` (a
file changed since it was read or planned), `read_only` (managed or plugin-owned files, a read-only store) and
`internal`; Burrow's errors map onto them through `burrow_core::error::Classified`. The UI branches on `kind` only;
`toAppError` in `src/api/index.ts` maps unknown kinds to `io`. The socket and `--json` carry the same shape.

- Rejected: English messages parsed in the page.
- Rejected: a numeric code table.

## Consequences

- New failure modes add a kind, not a string match.
- Field errors show under the field that caused them.
