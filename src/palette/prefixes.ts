/** What a prefix narrows the palette to (ADR 0031). */
export type PaletteMode = "commands" | "items" | "projects";

export interface Prefix {
  char: string;
  mode: PaletteMode;
  label: string;
  placeholder: string;
}

/** Typed first, each limits the palette to one kind; the footer offers them as buttons. */
export const PREFIXES: Prefix[] = [
  { char: ">", mode: "commands", label: "Commands", placeholder: "Run a menu command" },
  { char: "@", mode: "items", label: "Items", placeholder: "Go to an item" },
  { char: ":", mode: "projects", label: "Projects", placeholder: "Switch to a project" },
];

/** The prefix in the text's first character, if any, and the query after it. */
export function parsePrefix(text: string): { prefix: Prefix | null; query: string } {
  const prefix = PREFIXES.find((p) => text.startsWith(p.char)) ?? null;
  return { prefix, query: (prefix ? text.slice(prefix.char.length) : text).trim() };
}
