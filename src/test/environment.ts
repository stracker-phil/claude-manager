import type { Environment, ProfileInfo, ProjectInfo, Totals } from "../api";

export const DEMO_PROFILE: ProfileInfo = { path: "/Users/demo/.claude", name: "Default", displayPath: "~/.claude", isDefault: true };

export const DEMO_PROJECT: ProjectInfo = { path: "/Users/demo/work/northwind-notes", name: "northwind-notes", displayPath: "~/work/northwind-notes" };

const DEMO_TOTALS: Totals = {
  everySession: 18400,
  whenUsed: 5200,
  core: 16000,
  label: "≈ 18.4k",
  categories: [
    { category: "core", label: "Claude Code", tokens: 16000 },
    { category: "contextFiles", label: "Context files", tokens: 2400 },
  ],
  windows: [
    { window: 200000, label: "200k", share: 0.092, percent: "9%" },
    { window: 1000000, label: "1M", share: 0.0184, percent: "2%" },
  ],
  context: "9.2% of context",
  warning: false,
};

/** The demo environment: the default profile with the northwind-notes project, no items. */
export function environment(patch: Partial<Environment> = {}): Environment {
  return {
    profile: DEMO_PROFILE,
    project: DEMO_PROJECT,
    items: [],
    problems: [],
    totals: DEMO_TOTALS,
    model: "opus",
    outputStyle: null,
    connectorsPending: false,
    ...patch,
  };
}
