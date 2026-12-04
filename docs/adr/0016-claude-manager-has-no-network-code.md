# 0016. Claude Manager has no network code

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `network-policy`). Changed 2026-12-03: the
crate check comes from Burrow (`burrow_core::no_network`), no longer a copy of the sibling's code ([ADR
0049](0049-shared-code-comes-from-burrow.md)). Changed 2026-12-04: Burrow 0.6.0 lists the server crates too, so
the app's own list is gone.

## Context

The prototype counted tokens exactly through Anthropic's count-tokens endpoint with an API key and fetched a
frontmatter schema from a URL. Both added a secret, a host and failure modes to an app whose job is to read local
files.

## Decision

Claude Manager is offline: no HTTP client in the crate, no telemetry, update check or crash reporting. The webview
never reaches the network (CSP `connect-src ipc: http://ipc.localhost`); links open in the browser through
`tauri-plugin-opener`. Costs are local estimates (characters per token, tuned per content kind) marked with ≈; the
frontmatter schema is bundled. Unit tests scan `Cargo.toml` and `cargo tree` for Burrow's
`no_network::NETWORK_CRATES` (reqwest, hyper, ureq, updater and http plugins …) and the app's server crates
(tiny_http, axum, actix-web, warp). `docs/adapting.md` → Network hosts reads "None".

- Rejected: listed hosts: api.anthropic.com for exact counts (needs an API key in the Keychain).
- Rejected: a remote schema.
- Rejected: user-configured hosts.
- Rejected: a copy of the sibling's code (until 2026-12-03); copies drift and fixes don't travel (ADR 0049).

## Consequences

- No secrets, so no Keychain code (`secrets-in-keychain` does not apply).
- Adding exact counts later changes this record.
