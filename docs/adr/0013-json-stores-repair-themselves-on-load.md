# 0013. JSON stores repair themselves on load

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `json-stores-repair-on-load`);
reference implementation: Daybook ADR 0013.

## Context

The prototype's `JsonStore` normalized on read but surfaced other errors; an unparsable file stopped the
feature that used it.

## Decision

JSON stores go through `JsonStore` over `JsonFile` (`src-tauri/src/store/`): atomic writes, 0600, a missing
file loads defaults, unknown keys are ignored, an unparsable file is moved aside as
`<name>.<timestamp>.corrupt`. One typed camelCase `Settings` model, ts-rs generated, repaired on every load
and save (`Settings::repaired`). The same repair-on-load applies to Claude Code's `settings.json` as read
input: a broken file shows as a problem in the insights and is never rewritten by a scan.

- Rejected: failing on a bad file.
- Rejected: a settings whitelist in the handler (the prototype).

## Consequences

- Hand edits and old files never break the app.
- Every new setting needs a default and a repair rule with a test.
