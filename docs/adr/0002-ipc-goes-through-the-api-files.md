# 0002. IPC goes through the api files only

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `ipc-in-api-files`); reference
implementation: Taskboard ADR 0002.

## Context

The prototype called `invoke` from a shared `lib/api.ts` but read notifications in components, so a UI test
had to know the bridge. Modules could not be removed as a folder.

## Decision

Only `src/api/index.ts` and `src/<module>/api.ts` import `@tauri-apps/*`; everything else imports the `api`
object. UI tests mock exactly that object (`createApiMock()` in `src/test/apiMock.ts`), and
`src/test/boundary.test.ts` fails on any other import of `@tauri-apps/*`.

- Rejected: `invoke`/`listen` scattered through components.
- Rejected: one shared API file for every module.

## Consequences

- One visible, mockable contract per module.
- A new command needs its line in the api file and the mock in the same commit.
