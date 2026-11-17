import type { GlossaryEntry, GoToItem } from "../api";

/** An item as Go To lists it, with demo values; `patch` overrides any field. The places are the ones of a user skill. */
export function goToItem(patch: Partial<GoToItem> = {}): GoToItem {
  const id = patch.id ?? "skill:release-notes";
  return {
    id,
    name: "Release Notes",
    slug: "release-notes",
    detail: "Skill · User",
    icon: "skill",
    places: { sources: "user", types: "skill", files: "user", item: id, file: "file:/Users/demo/.claude/skills/release-notes/SKILL.md" },
    everySession: false,
    recent: false,
    ...patch,
  };
}

/** A glossary entry with demo text; the term is the key's last word. */
export function glossaryEntry(key: string, text = `What ${key} means.`): GlossaryEntry {
  return { key, term: key.split(":").at(-1) ?? key, text };
}
