# 0006. Code is organised in small feature modules

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `small-feature-modules`); reference
implementation: Taskboard ADR 0014.

## Context

The prototype was restructured once for maintainability and still had a 400-line composition root (`home-
view.tsx`) and services that reached into each other.

## Decision

Folders by feature: `src-tauri/src/<feature>/` (e.g. `scan/`, `environment/`, `cost/`, `edits/`, `insights/`)
with pure logic, a thin `commands.rs` and its tests, and a matching `src/<feature>/`. The core never imports a
feature; features register in an install list (`handlers.rs`, `src/modules.ts`). I/O at the edges, pure cores.
A trait only when a second implementation exists today (fakes count: the Claude Code filesystem, the `claude`
CLI, the terminal launcher). Files over ~400 lines of production code are split in the same step, without
asking.

- Rejected: layering by type (all commands in one place).
- Rejected: a trait per module.

## Consequences

- A feature can be read, tested and removed as a folder.
- Splitting is routine work inside a step, not a separate refactor.
