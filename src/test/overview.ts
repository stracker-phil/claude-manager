import type { CostRow, Insight, Link, Overview, Places, PreviewBlock, PreviewLayer, SessionPreview } from "../api";
import { CLAUDE_MD_ID, SKILL_ID } from "./listView";

const NO_PLACES: Places = { sources: null, types: null, files: null, item: null, file: null };

/** A link to the list row of item `id`; in Files mode it points to the file row `file`. */
export function link(label: string, id: string | null, patch: Partial<Link> = {}, file: string | null = null): Link {
  return { label, detail: "", places: { ...NO_PLACES, item: id, file }, ...patch };
}

export const CLAUDE_MD_LINK = link("CLAUDE.md", CLAUDE_MD_ID, { detail: "User" }, "file:/Users/demo/.claude/CLAUDE.md");
export const SKILL_LINK = link("Release Notes", SKILL_ID, { detail: "User" });
/** An item the demo list view does not show. */
export const HIDDEN_LINK = link("Archived Rule", "rule:archived", { detail: "Project" });

/** A row of the overview's cost tables: the user source with 4 items. */
export function costRow(patch: Partial<CostRow> = {}): CostRow {
  return { label: "User", icon: "user", mode: "sources", key: "user", items: "4", everySession: "1.2k", whenUsed: "300", ...patch };
}

export function insight(patch: Partial<Insight> = {}): Insight {
  return { key: "largestFile", kind: "largestFile", tone: "info", text: "CLAUDE.md is the largest file.", links: [], ...patch };
}

/** The demo overview: every session ≈ 18.4k with the core and context files, one insight, a donut of two arcs. */
export function overview(patch: Partial<Overview> = {}): Overview {
  return {
    lead: "What every new session starts with",
    everySession: "≈ 18.4k",
    whenUsed: "+5.2k",
    items: "12",
    bySource: [],
    byType: [],
    footnote: "Every figure is an estimate.",
    windows: [
      { window: 200000, label: "200k", share: 0.092, percent: "9%" },
      { window: 1000000, label: "1M", share: 0.0184, percent: "2%" },
    ],
    model: "opus",
    warning: false,
    insights: [insight({ links: [CLAUDE_MD_LINK] })],
    breakdown: [
      { category: "core", label: "Claude Code", tokens: 16000, amount: "16k", percent: "87%", items: [], note: "Claude Code's system prompt and built-in tools." },
      {
        category: "contextFiles",
        label: "Context files",
        tokens: 2400,
        amount: "2.4k",
        percent: "13%",
        items: [
          { link: CLAUDE_MD_LINK, amount: "≈ 420" },
          { link: HIDDEN_LINK, amount: "≈ 90" },
        ],
        note: null,
      },
    ],
    donut: [
      { category: "core", label: "Claude Code", amount: "16k", percent: "87%", start: 0, sweep: 0.87 },
      { category: "contextFiles", label: "Context files", amount: "2.4k", percent: "13%", start: 0.87, sweep: 0.13 },
    ],
    panel: {
      percent: "9.2%",
      caption: "before you type",
      bars: [
        { label: "200k context", used: "9.2% used", segments: [{ category: "core", share: 0.08 }, { category: "contextFiles", share: 0.012 }] },
        { label: "1M context", used: "1.8% used", segments: [{ category: "core", share: 0.016 }, { category: "contextFiles", share: 0.0024 }] },
      ],
      modelLine: "Model setting: opus",
    },
    ...patch,
  };
}

export function previewBlock(patch: Partial<PreviewBlock> = {}): PreviewBlock {
  return {
    key: "core",
    title: "Claude Code",
    subtitle: "System prompt and built-in tools",
    category: "core",
    tokens: 16000,
    amount: "≈ 16k",
    link: null,
    lines: [],
    content: [],
    note: null,
    ...patch,
  };
}

export function previewLayer(patch: Partial<PreviewLayer> = {}): PreviewLayer {
  return {
    key: "user",
    label: "User",
    icon: "user",
    amount: "2.4k",
    on: true,
    turnedOff: false,
    switched: false,
    hint: "Preview the session without User",
    ...patch,
  };
}

/** The demo preview: the core block and the user CLAUDE.md with one import line, a User and a Project layer. */
export function sessionPreview(patch: Partial<SessionPreview> = {}): SessionPreview {
  return {
    blocks: [
      previewBlock(),
      previewBlock({
        key: CLAUDE_MD_ID,
        title: "CLAUDE.md",
        subtitle: "User · loaded every session",
        category: "contextFiles",
        tokens: 420,
        amount: "≈ 420",
        link: CLAUDE_MD_LINK,
        lines: [{ link: link("docs/style.md", "import:demo", { detail: "imported" }), amount: "40", depth: 1 }],
      }),
    ],
    layers: [previewLayer(), previewLayer({ key: "project", label: "Project", icon: "project", amount: "60" })],
    tokens: 18400,
    total: "≈ 18.4k",
    actualTokens: 18400,
    change: null,
    delta: null,
    windows: [{ window: 200000, label: "200k", share: 0.092, percent: "9%" }],
    context: "9.2% of context",
    warning: false,
    lead: "What a new session starts with, in order.",
    ...patch,
  };
}
