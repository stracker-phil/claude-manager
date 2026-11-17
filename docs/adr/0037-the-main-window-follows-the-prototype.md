# 0037. The main window follows the prototype

## Status

Accepted (2026-11-17). Supersedes [0024](0024-the-look-is-native.md). Takes the family catalog's `native-look`
option for an owner-approved mockup (app-blueprint: `native-look` → Options); sibling records: Taskboard ADR
0017, Daybook ADR 0026.

## Context

ADR 0024 treated the Glaze prototype as a feature mockup and rejected its look. The owner then compared the port
with the prototype and approved the prototype as the mockup for the main window: the type colors, the dark header
and sidebar, the title-bar project with its path, the list headers and two-line rows, the donut with its
percentage and bars, and the status bar's selection and hints were what he expected to see. The family rule allows
a main window to follow an owner-approved mockup while Settings and behavior keep the family language.

## Decision

The prototype's screens (`docs/plan/prototype-screens/`, not in the repo) are the approved mockup for the main
window. The port follows their layout, colors and density, not their pixels, and applies them step by step
(`docs/ux.md`). What stays from the family:

- Every color is a palette token (ADR 0025); the prototype's hues become named Apple system colors: context files
  and rules blue, memory yellow, skills and commands purple, agents green, output style orange, MCP magenta,
  settings and hooks neutral, the core grey. Item and type icons carry their type's color.
- Settings, menus, the palette, sheets, tooltips, scrollbars, keys and stable controls follow the family language
  (ADRs 0027–0034).
- Port improvements stay where they beat the prototype: the kind line above the detail title, the property table,
  the detail strip's Show Source and Show History, the plan-review sheet, Session Preview's source switches,
  Environment's "Worth a look", the empty states, Sort by Cost, nested import rows, the Settings window and the
  palette's prefixes.
- Labels follow Claude Code's `/context` for cost categories ("Skills & commands", "Custom agents", "MCP tools")
  and the prototype's Title Case plurals for types ("Context Files", "MCP Servers").

- Rejected: keeping the native look (ADR 0024); the owner wants the prototype.
- Rejected: following the prototype in pixels, its Glaze components and its literal colors.
- Rejected: restyling Settings after the prototype.

## Consequences

- `docs/ux.md` describes the main window as the prototype draws it; each gap is closed in a plan step.
- The Default appearance gets a dark chrome (ADR 0039) and the status bar carries the selection (ADR 0038).
- A later change of the main window's look needs the owner's approval of a new mockup or a new record.
