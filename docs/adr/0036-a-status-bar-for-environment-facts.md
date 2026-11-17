# 0036. A status bar for environment facts

## Status

Accepted (2026-11-16). Superseded by [0038](0038-the-status-bar-shows-the-selection-and-key-hints.md). Inherited from the family catalog (app-blueprint: `status-bar`); reference
implementation: Taskboard ADR 0060.

## Context

The prototype's always-visible status bar carried the selection's cost, the environment's every-session cost
with the preview change, and an amber warning above a threshold.

## Decision

A ~32px status bar under the content panel on `--window-bg` holds app-wide facts: the environment's every-
session cost (≈, with the preview change while layers are toggled), the warning tone above the threshold from
Settings, and background work (scanning) fading in after 300ms. The selection's cost stays with the selection
in the list and detail. Details are tooltips; the empty bar drags the window.

- Rejected: no status bar.
- Rejected: view facts in the status bar.

## Consequences

- The environment cost stays visible with the sidebar hidden.
- Only app facts get a slot; a new one needs a reason.
