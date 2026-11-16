# 0001. Every rule lives in Rust; the page asks, renders and forwards intent

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `rust-owns-the-logic`); reference
implementation: Taskboard ADR 0001.

## Context

The Glaze prototype split its logic: the Node backend scanned profiles, projects and plugins, while the page
resolved the environment (precedence and shadowing between sources), derived the list and its grouping, built
the insights, named items, split Markdown into sections and estimated what an edit costs. Several rules
existed twice (settings defaults, type aliases) and most page rules had no tests.

## Decision

Every rule lives in Rust: scanning profiles, projects, managed settings and plugins; resolving an environment
(which item wins, which is shadowed); the every-session and when-used cost of each item and of the
environment; grouping, filtering and sorting the list; the insights; item names and slugs; frontmatter and
Markdown parsing; validation of names, descriptions and fields; and the text the app shows. The React page
asks for data, renders it and sends intent (an id, a draft, a command id).

- Rejected: keeping the prototype's split; rules end up duplicated or untested.
- Rejected: moving view state (selection, open disclosures, the draft being typed) into Rust; that stays in
  the page.

## Consequences

- Each rule has one copy, unit-tested without a DOM, and the CLI gets the same answers as the window.
- Migrating a prototype feature means porting its TypeScript rule to Rust, not copying it into `src/`.
