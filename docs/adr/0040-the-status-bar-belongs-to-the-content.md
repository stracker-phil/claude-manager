# 0040. Under Default the status bar belongs to the content

## Status

Accepted (2026-11-17). Amends [0039](0039-default-appearance-dark-chrome-light-content.md): its list of what
the dark chrome paints no longer includes the status bar.

## Context

ADR 0039 painted everything on `--window-bg` from the chrome palette, the status bar included. The approved
prototype (ADR 0037) draws the status bar light, under the list and detail, and the status bar now speaks about
the selection (ADR 0038).

## Decision

Under Default the status bar takes the light palette, like the content panel. The content panel runs flush to
the window's right and bottom edges with only its top-left corner rounded, so no dark margin frames the light
status bar; the status bar sits on `--panel-bg` under a hairline. Automatic, Light and Dark are unchanged.

- Rejected: a dark status bar under Default; it splits the selection's facts from the content they describe.

## Consequences

- Under Default the dark chrome is the toolbar strip and the sidebar with its cost summary.
