/** Palette rows whose id ends in a project folder or an item (`switch:<folder>`, `goto:<item>`): the usage log
 *  keeps their family only, never what follows. */
const ARGUMENT_FAMILIES = ["goto:", "switch:"];

/** The id a command is recorded under: a family's row by its family alone (`switch:<folder>` is `switch`). Rust
 *  cuts every other family's argument after its second colon. */
export function usageIdOf(id: string): string {
  const family = ARGUMENT_FAMILIES.find((prefix) => id.startsWith(prefix));
  return family ? family.slice(0, -1) : id;
}

/** The kind of page the main window shows: the sidebar's mode or the session preview, never which item or group. */
export function mainRoute(mode: string, sidebarKind: string): string {
  if (sidebarKind === "sessionPreview") return "sessions";
  if (sidebarKind === "environment") return "environment";
  return `list/${mode}`;
}
