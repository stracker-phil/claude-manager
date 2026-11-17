import { useList } from "../list/state";
import type { PageCommand } from "./registry";

/** Go → a type: the type ids and plurals in the type table's order (Rust's `TYPES`). */
const TYPES: [string, string][] = [
  ["claude-md", "CLAUDE.md Files"],
  ["rule", "Rules"],
  ["skill", "Skills"],
  ["agent", "Agents"],
  ["command", "Commands"],
  ["hook", "Hooks"],
  ["mcp-server", "MCP Servers"],
  ["output-style", "Output Styles"],
  ["settings", "Settings Files"],
  ["memory", "Memory Notes"],
];

const list = () => useList.getState();

/** The sidebar's and the list's commands; their keys are menu accelerators (View, Edit → Find…, Go). */
export const LIST_COMMANDS: PageCommand[] = [
  { id: "view.environment", title: "Environment", run: () => list().selectSidebar({ kind: "environment" }) },
  { id: "view.sessionPreview", title: "Session Preview", run: () => list().selectSidebar({ kind: "sessionPreview" }) },
  { id: "view.sources", title: "Sources", run: () => list().setMode("sources") },
  { id: "view.types", title: "Types", run: () => list().setMode("types") },
  { id: "view.files", title: "Files", run: () => list().setMode("files") },
  { id: "list.everySessionOnly", title: "Every Session Only", run: () => list().toggleEverySessionOnly() },
  { id: "list.sortByCost", title: "Sort by Cost", run: () => list().toggleSortByCost() },
  { id: "list.search", title: "Find", run: () => list().focusSearch() },
  ...TYPES.map(([type, title]) => ({ id: `go.type.${type}`, title, run: () => list().jumpToType(type) })),
];
