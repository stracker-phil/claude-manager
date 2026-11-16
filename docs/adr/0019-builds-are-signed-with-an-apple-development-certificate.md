# 0019. Builds are signed with an Apple Development certificate

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `signing`); reference implementation:
Taskboard ADR 0053.

## Context

macOS ties privacy grants (Full Disk Access for reading folders like `~/Library`, Files and Folders) to the
signing identity; an ad hoc signature loses them on every rebuild.

## Decision

`scripts/sign-app.sh` signs with `$CLAUDE_MANAGER_SIGN_IDENTITY`, else the first valid "Apple Development"
identity picked by SHA-1 hash, else "Claude Manager Local Signing" from `scripts/create-signing-cert.sh`, else
ad hoc. Tauri builds with `signingIdentity: "-"`; install and launch re-sign. The running app quits before its
files are re-signed.

- Rejected: local certificate only.
- Rejected: ad hoc only.
- Rejected: Developer ID and notarization.

## Consequences

- Grants survive rebuilds.
- The first build with a new identity resets grants; the owner is warned.
