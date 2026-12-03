# 0017. Hardened runtime, strict CSP and no navigation

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `hardened-runtime`). Changed 2026-12-03:
the navigation guard comes from Burrow (`burrow_tauri::navigation`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)).

## Context

The webview renders files other people wrote (plugin skills and agents) and can call commands that write to the
owner's Claude Code setup.

## Decision

`scripts/sign-app.sh` signs with `--options runtime`; no entitlements file (launching a terminal uses `open`, not
Apple Events). The CSP in `tauri.conf.json` is strict: `script-src 'self'; frame-src 'none'; object-src 'none';
base-uri 'none'; form-action 'none'`, `style-src-elem 'self'` in `csp`, `img-src 'self' data:`. A navigation-guard
plugin on every webview (`burrow_tauri::navigation`: `guard()`, `is_app_page`, tested in Burrow) keeps it on app
pages; links go through `open_url`.

- Rejected: the App Sandbox (blocks reading arbitrary Claude Code folders and the socket).
- Rejected: notarization.
- Rejected: CSP alone.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- A script injected through a rendered file has nowhere to go.
- A terminal app that needs AppleScript later needs an entitlement and a release-build test.
