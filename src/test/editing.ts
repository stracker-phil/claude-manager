import type { Draft, DraftCheck, DraftValue, EditForm, FieldSpec, FileDiff, PlanView } from "../api";
import { SKILL_ID, SKILL_PATH } from "./listView";

const spec = (patch: Partial<FieldSpec> & Pick<FieldSpec, "key" | "label">): FieldSpec => ({
  kind: "string",
  description: "",
  required: false,
  options: [],
  allowCustom: false,
  maxLength: null,
  default: null,
  ...patch,
});

/** The schema fields of the demo skill form, in the order the editor shows them. */
export const SKILL_SPECS: FieldSpec[] = [
  spec({ key: "name", label: "Name", required: true }),
  spec({ key: "description", label: "Description", kind: "text", description: "What the skill does and when to use it", required: true, maxLength: 1024 }),
  spec({ key: "model", label: "Model", kind: "enum", options: ["sonnet", "opus", "haiku"], allowCustom: true }),
  spec({ key: "effort", label: "Effort", kind: "enum", options: ["low", "medium", "high"] }),
  spec({ key: "disable-model-invocation", label: "Disable Model Invocation", kind: "boolean", default: false }),
  spec({ key: "allowed-tools", label: "Allowed Tools", kind: "csv" }),
  spec({ key: "paths", label: "Paths", kind: "list" }),
];

export const text = (value: string): DraftValue => ({ kind: "text", text: value });
export const flag = (on: boolean | null): DraftValue => ({ kind: "flag", on });
export const list = (...items: string[]): DraftValue => ({ kind: "list", items });

/** The Release Notes skill's draft as the editor opens it; `values` override single fields. */
export function skillDraft(values: Record<string, DraftValue> = {}, body = "Collect the merged pull requests and group them by area."): Draft {
  const base: Record<string, DraftValue> = {
    name: text("Release Notes"),
    description: text("Drafts release notes from merged pull requests."),
    model: text(""),
    effort: text(""),
    "disable-model-invocation": flag(null),
    "allowed-tools": list("Read", "Grep"),
    paths: list(),
  };
  const merged = { ...base, ...values };
  return { kind: "markdown", fields: SKILL_SPECS.map(({ key }) => ({ key, value: merged[key] })), body };
}

export const noErrors = (): DraftCheck => ({ errors: [], cost: null });

/** An edit form for the Release Notes skill (the row `SKILL_ID`); `patch` overrides any field. */
export function editForm(patch: Partial<EditForm> = {}): EditForm {
  return {
    id: SKILL_ID,
    draft: skillDraft(),
    specs: SKILL_SPECS,
    kept: [{ key: "x-team", label: "x-team", value: { kind: "text", text: "docs" } }],
    titleField: "name",
    title: "Release Notes",
    kindLabel: "Skill",
    displayPath: "~/.claude/skills/release-notes/SKILL.md",
    language: "markdown",
    base: "base-1",
    check: noErrors(),
    ...patch,
  };
}

/** A form for a file edited as text; the demo file is Markdown, pass `language: "plain"` for other text. */
export function textForm(patch: Partial<EditForm> = {}): EditForm {
  return editForm({
    id: "file:/Users/demo/.claude/skills/notes.md",
    draft: { kind: "text", text: "First line\nSecond line\n" },
    specs: [],
    kept: [],
    titleField: null,
    title: "notes.md",
    kindLabel: "File",
    displayPath: "~/.claude/skills/notes.md",
    ...patch,
  });
}

/** A file diff: line 2 of the description changed, one line of context either side. */
export function fileDiff(patch: Partial<FileDiff> = {}): FileDiff {
  return {
    path: SKILL_PATH,
    displayPath: "~/.claude/skills/release-notes/SKILL.md",
    lines: [
      { kind: "same", old: 1, new: 1, text: "---" },
      { kind: "removed", old: 2, new: null, text: "description: Drafts release notes." },
      { kind: "added", old: null, new: 2, text: "description: Drafts release notes from merged pull requests." },
      { kind: "same", old: 3, new: 3, text: "---" },
    ],
    rows: [
      { left: { number: 1, text: "---", changed: false }, right: { number: 1, text: "---", changed: false } },
      {
        left: { number: 2, text: "description: Drafts release notes.", changed: true },
        right: { number: 2, text: "description: Drafts release notes from merged pull requests.", changed: true },
      },
      { left: { number: 3, text: "---", changed: false }, right: { number: 3, text: "---", changed: false } },
    ],
    hunks: [{ start: 0, end: 3 }],
    firstLine: 1,
    firstRow: 1,
    added: 1,
    removed: 1,
    ...patch,
  };
}

/** A plan with one changed file; `patch` overrides any field. */
export function planView(patch: Partial<PlanView> = {}): PlanView {
  return {
    id: "plan-1",
    summary: "Save Release Notes",
    files: [fileDiff()],
    cost: {
      before: { everySession: 90, whenUsed: 1200 },
      after: { everySession: 110, whenUsed: 1200 },
      counted: true,
      text: "Every session ≈ 90 → 110 (+20)",
    },
    changed: true,
    ...patch,
  };
}
