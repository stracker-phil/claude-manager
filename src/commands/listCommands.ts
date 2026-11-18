import { focusPane } from "../lib/focus";
import { useList } from "../list/state";
import { useSessions } from "../sessions/state";
import type { PageCommand, PageCommandFamily } from "./registry";

/** Go → a type: the type ids and plurals in the type table's order (Rust's `TYPES`). */
const TYPES: [string, string][] = [
  ["claude-md", "Context Files"],
  ["memory", "Memory"],
  ["rule", "Rules"],
  ["skill", "Skills"],
  ["agent", "Agents"],
  ["command", "Commands"],
  ["hook", "Hooks"],
  ["mcp-server", "MCP Servers"],
  ["output-style", "Output Styles"],
  ["settings", "Settings Files"],
];

const list = () => useList.getState();

/** The sidebar's and the list's commands; their keys are menu accelerators (View, List → Find…, Go). */
export const LIST_COMMANDS: PageCommand[] = [
  { id: "view.environment", title: "Environment", run: () => list().selectSidebar({ kind: "environment" }) },
  {
    id: "view.sessionPreview",
    title: "Session Preview",
    run: () => {
      useSessions.getState().select(null);
      list().selectSidebar({ kind: "sessionPreview" });
    },
  },
  { id: "view.sources", title: "Sources", run: () => list().setMode("sources") },
  { id: "view.types", title: "Types", run: () => list().setMode("types") },
  { id: "view.files", title: "Files", run: () => list().setMode("files") },
  { id: "list.everySessionOnly", title: "Every Session Only", run: () => list().toggleEverySessionOnly() },
  { id: "list.sortByCost", title: "Sort by Cost", run: () => list().toggleSortByCost() },
  { id: "list.search", title: "Find", run: () => list().focusSearch() },
  { id: "go.type.all", title: "All Types", run: () => list().jumpTo("types", { kind: "all" }) },
  ...TYPES.map(([type, title]) => ({ id: `go.type.${type}`, title, run: () => list().jumpToType(type) })),
  { id: "view.focusPane.previous", title: "Focus Previous Pane", run: () => focusPane(-1) },
  { id: "view.focusPane.next", title: "Focus Next Pane", run: () => focusPane(1) },
];

/** Go → Source and Location: the group keyed by the rest of the id, as Rust's menu items name it. */
export const LIST_FAMILIES: PageCommandFamily[] = [
  { prefix: "go.source.", title: "Source", run: (key) => list().jumpTo("sources", { kind: "group", key }) },
  { prefix: "go.location.", title: "Location", run: (key) => list().jumpTo("files", { kind: "group", key }) },
];
