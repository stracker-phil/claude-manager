# 0014. Page reads go through TanStack Query; file changes invalidate them

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `reads`); reference implementation:
Taskboard ADR 0018.

## Context

The page pulls a lot of data: the environment, every item with its cost, file trees, item documents, history.
Claude Code's files change outside the app at any time.

## Decision

Page reads go through hooks in `src/queries/` (`staleTime: Infinity`, no retry, one `queryClient` per window).
A supervised file watcher in Rust (FSEvents) watches the profile, project and plugin folders of the open
environment and emits `environment_changed` with the scope; `src/queries/useEvents.ts` maps each event to the
query keys it invalidates. zustand keeps UI-only state (selection, disclosures, drafts).

- Rejected: store + pushes (Rust pushes most data).
- Rejected: polling.
- Rejected: re-reading on selection (the prototype's workaround).

## Consequences

- An outside edit shows up without a refresh command.
- Every new query key has an invalidation rule.
