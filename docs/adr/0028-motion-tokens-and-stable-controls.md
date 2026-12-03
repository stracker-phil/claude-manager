# 0028. Motion tokens and stable controls

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `motion-and-stable-controls`). Changed
2026-12-03: the motion tokens and hooks come from Burrow (`@burrow/ui`), no longer a copy of the sibling's code
([ADR 0049](0049-shared-code-comes-from-burrow.md)).

## Context

Several prototype fixes were about things that jumped: a sidebar that changed width between views, table rows that
changed height on focus, chevrons that appeared and moved content.

## Decision

Motion uses the tokens in `@burrow/ui/styles/motion.css` (the app adds its own in `src/styles/motion.css`) and
Burrow's hooks (`useGlide`, `useListGlide`, `useHeightGlide`, `usePresence`, `useFlash`). A click never changes
what is under the cursor; lists keep their order while in use; controls keep their size; optional buttons keep
their slot; what appears fades in, what moves glides; folding into "…" follows the window width only.
`scripts/dev/e2e.sh` checks it.

- Rejected: literal durations.
- Rejected: fixing jumps case by case.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- The same click does the same thing again.
- Every UI change runs `e2e.sh`.
