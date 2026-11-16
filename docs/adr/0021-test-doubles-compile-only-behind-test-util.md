# 0021. Test doubles compile only behind test-util

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `test-doubles-behind-test-util`);
reference implementation: Taskboard ADR 0006.

## Context

Integration tests and the debug build need the fake Claude Code home, the stand-in `claude` CLI and the
recording terminal launcher; the release build must ship none of them.

## Decision

Test doubles, fixtures and the demo seed live in `src-tauri/src/test_support/` under `cfg(any(test, feature =
"test-util", debug_assertions))`. The crate lists itself as a dev-dependency with `test-util`, so integration
tests in `src-tauri/tests/` see them.

- Rejected: compiling them unconditionally.
- Rejected: a separate crate.

## Consequences

- Release binaries carry no fakes.
- A new fake goes into `test_support/`, not next to the real code.
