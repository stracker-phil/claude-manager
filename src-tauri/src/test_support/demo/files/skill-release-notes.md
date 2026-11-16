---
name: release-notes
description: Drafts release notes from the merged changes since the last tag, grouped by feature, fix and chore.
allowed-tools: Bash(git log:*), Read
---

# Release notes

1. Run `scripts/collect.sh` to list the commits since the last tag.
2. Group them with `template.md` as the outline.
3. Leave out internal refactors unless they change behavior.
