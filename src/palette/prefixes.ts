import type { PalettePrefix } from "@burrow/ui";

/** What a prefix narrows the palette to (ADR 0031). */
export type PaletteMode = "commands" | "items" | "projects";

export type Prefix = PalettePrefix<PaletteMode>;

/** Typed first, each limits the palette to one kind; the footer offers them as buttons. */
export const PREFIXES: Prefix[] = [
  { char: ">", mode: "commands", label: "Commands", placeholder: "Run a menu command" },
  { char: "@", mode: "items", label: "Items", placeholder: "Go to an item" },
  { char: ":", mode: "projects", label: "Projects", placeholder: "Switch to a project" },
];
