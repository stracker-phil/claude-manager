# 0028. Motion tokens and stable controls

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `motion-and-stable-controls`);
reference implementation: DataBee ADR 0041.

## Context

Several prototype fixes were about things that jumped: a sidebar that changed width between views, table rows
that changed height on focus, chevrons that appeared and moved content.

## Decision

Motion uses the tokens in `src/styles/motion.css` and the helpers in `src/lib/motion.ts` (`useGlide`,
`useListGlide`, `useHeightGlide`, `usePresence`, `useFlash`). A click never changes what is under the cursor;
lists keep their order while in use; controls keep their size; optional buttons keep their slot; what appears
fades in, what moves glides; folding into "…" follows the window width only. `scripts/dev/e2e.sh` checks it.

- Rejected: literal durations.
- Rejected: fixing jumps case by case.

## Consequences

- The same click does the same thing again.
- Every UI change runs `e2e.sh`.
