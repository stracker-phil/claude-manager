# 0013. JSON stores repair themselves on load

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `json-stores-repair-on-load`). Changed
2026-12-03: `JsonStore`, `JsonFile` and `lenient` come from Burrow (`burrow_core`), no longer a copy of the
sibling's code ([ADR 0049](0049-shared-code-comes-from-burrow.md)). Changed 2026-12-15: a broken `settings.json` or
`keybindings.json` moved aside at launch shows on Settings → Status.

## Context

The prototype's `JsonStore` normalized on read but surfaced other errors; an unparsable file stopped the feature
that used it.

## Decision

JSON stores go through `JsonStore` over `JsonFile` (`burrow_core::json_store`, `burrow_core::json_file`,
re-exported by `src-tauri/src/store/`): atomic writes, 0600, a missing file loads defaults, unknown keys are
ignored, an unparsable file is moved aside as `<name>.<timestamp>.corrupt`; when that happens to the owner's
`settings.json` or `keybindings.json`, Settings → Status says so and names the kept copy. One typed camelCase `Settings` model,
ts-rs generated, repaired on every load and save (`Settings::repaired`). The same repair-on-load applies to Claude
Code's `settings.json` as read input: a broken file shows as a problem in the insights and is never rewritten by a
scan.

- Rejected: failing on a bad file.
- Rejected: a settings whitelist in the handler (the prototype).
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- Hand edits and old files never break the app.
- Every new setting needs a default and a repair rule with a test.
