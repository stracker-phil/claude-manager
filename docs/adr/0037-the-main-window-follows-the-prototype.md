# 0037. The main window follows the prototype

## Status

Accepted (2026-11-16). Inherited from the family catalog (app-blueprint: `native-look`), taking its option for an
owner-approved mockup. Changed 2026-11-17: the main window follows the approved prototype instead of the native
look. Changed 2026-12-03: the earlier record of the native look is folded into this one.

## Context

The Glaze prototype was first treated as a feature mockup, and the port took the native look: SF Pro, neutral
greys, inset groups, a three-pane window with the project and profile as toolbar pop-up buttons. The owner then
compared the port with the prototype and approved the prototype as the mockup for the main window: the type colors,
the dark header and sidebar, the title-bar project with its path, the list headers and two-line rows, the donut
with its percentage and bars, and the status bar's selection and hints. The family rule allows a main window to
follow an owner-approved mockup while Settings and behavior keep the family language.

## Decision

The prototype's screens are the approved mockup for the main window; `docs/ux.md` describes the main window as they
draw it. The port follows their layout, colors and density, not their pixels. What stays from the family:

- Every color is a palette token (ADR 0025); the prototype's hues become named Apple system colors: context files
  and rules blue, memory yellow, skills and commands purple, agents green, output style orange, MCP magenta,
  settings and hooks neutral, the core grey. Item and type icons carry their type's color.
- Settings, menus, the palette, sheets, tooltips, scrollbars, keys and stable controls follow the family language
  (ADRs 0027–0034).
- Port improvements stay where they beat the prototype: the kind line above the detail title, the property table,
  Show Source and Show History, the plan-review sheet, Session Preview's source switches, Environment's "Worth a
  look", the empty states, Sort by Cost, nested import rows, the Settings window and the palette's prefixes.
- Labels follow Claude Code's `/context` for cost categories ("Skills & commands", "Custom agents", "MCP tools")
  and the prototype's Title Case plurals for types ("Context Files", "MCP Servers").

- Rejected: the native look (2026-11-16 to 2026-11-17); the owner approved the prototype as the mockup.
- Rejected: following the prototype in pixels, its Glaze components and its literal colors.
- Rejected: restyling Settings after the prototype.

## Consequences

- The Default appearance gets a dark chrome (ADR 0040) and the status bar carries the selection (ADR 0038).
- A later change of the main window's look needs the owner's approval of a new mockup and an update of this record.
