import type { SidebarMode } from "../api";

/** The glossary term of a sidebar group: a source in Sources and Files mode (every plugin is one term); Types mode's
 *  groups say how their type loads already. */
export function groupTerm(mode: SidebarMode, key: string): string | null {
  if (mode === "types") return null;
  return `source:${key.startsWith("plugin:") ? "plugin" : key}`;
}

/** A tooltip of several parts, one per line; undefined when none has text. */
export function tooltip(...parts: (string | null | undefined)[]): string | undefined {
  const text = parts.filter((part): part is string => !!part).join("\n");
  return text || undefined;
}
