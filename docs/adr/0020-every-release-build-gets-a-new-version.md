# 0020. Every release build gets a new version

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `release-versions`); reference
implementation: Taskboard ADR 0054.

## Context

The installed app should name exactly one commit, and installs must be told apart.

## Decision

`bun run release major|minor|patch|X.Y.Z` (`scripts/release.sh`) is the only way to release: clean tree,
version moved forward in `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock`, build, install
(`scripts/install.sh`), commit "Release X.Y.Z", local tag `vX.Y.Z`, `scripts/clean-build.sh`. Minor for new
features and breaking changes, patch otherwise; major only with the owner's explicit approval. A Rust test
keeps the three version strings equal. Semver from 1.0.0.

- Rejected: a fixed version.
- Rejected: build numbers or dates.
- Rejected: a bump per commit.
- Rejected: strict-semver majors for breaking changes.

## Consequences

- A tagged version is never built twice.
- `install.sh` restarts a running release app, never a debug one.
