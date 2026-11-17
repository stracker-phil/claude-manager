import { ranked } from "../lib/rank";
import type { PaletteCommand } from "./commands";
import type { PaletteMode } from "./prefixes";

interface Section {
  heading: string;
  commands: PaletteCommand[];
}

/** While searching everything, at most this many items show below the commands. */
export const MIXED_ITEM_LIMIT = 8;

const searchText = (c: PaletteCommand): [string, string] => [c.label, `${c.section} ${c.detail ?? ""}`];

/** Grouped under their sections while nothing is typed, else one list under `heading`, best match first; ties keep
 *  their order, so recently opened items stay first (ADR 0031). */
function sectionsFor(commands: PaletteCommand[], query: string, heading: string, limit?: number): Section[] {
  if (query) {
    const matches = ranked(commands, query, searchText).slice(0, limit);
    return matches.length > 0 ? [{ heading, commands: matches }] : [];
  }
  const sections = new Map<string, PaletteCommand[]>();
  for (const command of commands) sections.set(command.section, [...(sections.get(command.section) ?? []), command]);
  return [...sections].map(([title, list]) => ({ heading: title, commands: list }));
}

/** What the palette lists for a prefix's mode (none: everything) and a query: the menus' commands and the Settings
 *  pages; `@` the items; `:` the projects and their actions. Without a prefix, a query also finds items and recent
 *  projects below the commands. */
export function paletteSections(
  mode: PaletteMode | null,
  query: string,
  rows: { commands: PaletteCommand[]; items: PaletteCommand[]; projects: PaletteCommand[]; projectActions: PaletteCommand[] },
): Section[] {
  switch (mode) {
    case "commands":
      return sectionsFor(rows.commands.filter((c) => !c.settings), query, "Commands");
    case "items":
      return sectionsFor(rows.items, query, "Items");
    case "projects":
      return sectionsFor([...rows.projects, ...rows.projectActions], query, "Projects");
    case null:
      if (!query) return sectionsFor(rows.commands, query, "Commands");
      return [
        ...sectionsFor(rows.commands, query, "Commands"),
        ...sectionsFor(rows.items, query, "Items", MIXED_ITEM_LIMIT),
        // Not the project actions: Open Project is a menu command already.
        ...sectionsFor(rows.projects, query, "Projects"),
      ];
  }
}
