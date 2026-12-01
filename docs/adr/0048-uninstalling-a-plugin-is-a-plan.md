# 0048. Uninstalling a plugin is a plan

## Status

Accepted (2026-12-01).

## Context

Plugins were read-only: the writer refused everything below a profile's `plugins/` folder. Removing a plugin you
no longer use meant running `claude plugin uninstall` or editing Claude Code's files by hand. Claude Code keeps a
plugin in three places: its install in `plugins/installed_plugins.json`, its switch in `enabledPlugins` of the
settings files, and a copy of its files in `plugins/cache/<marketplace>/<name>/<version>`.

## Decision

Uninstall Plugin… is a plan like Remove… (ADR 0047), reviewed in the same sheet and recorded in History.

- The install that applies to the open environment is cut from `installed_plugins.json` as text: the whole
  `plugins.<id>` member, or only its array element when other projects have installs of their own.
- `enabledPlugins.<id>` is cut from the settings file of the install's scope (user, project or local). Other
  settings files that name the plugin keep it, and the review says so.
- The install folder goes to the Trash only when it lies in the profile's `plugins/cache` and no other install
  uses it. A plugin from a local folder or a marketplace checkout keeps its files, and the review says where.
- The write policy keeps `plugins/` read-only except each profile's `installed_plugins.json` and `plugins/cache`.
  Plugin items stay read-only for Edit, Move and Remove…: their source is.

- Rejected: running `claude plugin uninstall`. It would skip the review and History, and add a second write path
  (ADR 0007).
- Rejected: only turning the plugin off. That's a switch, not an uninstall, and the plugin would stay listed.

## Consequences

- Claude Manager writes a Claude Code internal file whose format may change; a format it can't read leaves the
  plan unbuilt (`not_found`) rather than guessing.
- Revert restores all three parts from History, the cache folder included.
- Marketplaces stay registered in `known_marketplaces.json`; removing a marketplace is not offered.
