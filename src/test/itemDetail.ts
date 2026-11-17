import type { Block, Inline, ItemDetail, OutlineEntry } from "../api";
import { SKILL_ID, SKILL_PATH } from "./listView";

/** An item's detail with demo values (the Release Notes skill); `patch` overrides any field. */
export function itemDetail(patch: Partial<ItemDetail> = {}): ItemDetail {
  return {
    id: SKILL_ID,
    icon: "skill",
    title: "Release Notes",
    kindLabel: "Skill",
    sourceLabel: "User",
    slug: "release-notes",
    lead: "Drafts release notes from merged pull requests.",
    notice: null,
    stateNote: null,
    winner: null,
    facts: { costs: ["90 every session", "1.2k when used"], counted: true, issues: "No issues", tone: null },
    issues: [],
    loadReason: "Its description loads at session start; the rest when Claude or you use it",
    properties: [],
    cost: { everySession: "≈ 90", whenUsed: "+1.2k", counted: true },
    path: SKILL_PATH,
    displayPath: "~/.claude/skills/release-notes/SKILL.md",
    shortPath: "~/.claude/skills/release-notes/SKILL.md",
    readOnly: false,
    body: [],
    bodyCaption: null,
    outline: [],
    files: [],
    newFileRow: null,
    groups: [],
    imports: [],
    source: null,
    ...patch,
  };
}

export const text = (value: string): Inline => ({ kind: "text", text: value });

export const paragraph = (...content: (Inline | string)[]): Block => ({
  kind: "paragraph",
  content: content.map((inline) => (typeof inline === "string" ? text(inline) : inline)),
});

export const heading = (level: number, id: string, title: string): Block => ({ kind: "heading", level, id, content: [text(title)] });

export const outlineEntry = (level: number, id: string, title: string): OutlineEntry => ({ level, id, text: title });

/** A body with an Overview (level 1) holding a Details section (level 2), then a Usage section (level 1). */
export function outlinedBody(): { body: Block[]; outline: OutlineEntry[] } {
  return {
    body: [
      heading(1, "overview", "Overview"),
      paragraph("Opening text."),
      heading(2, "details", "Details"),
      paragraph("Detail text."),
      heading(1, "usage", "Usage"),
      paragraph("Usage text."),
    ],
    outline: [outlineEntry(1, "overview", "Overview"), outlineEntry(2, "details", "Details"), outlineEntry(1, "usage", "Usage")],
  };
}
