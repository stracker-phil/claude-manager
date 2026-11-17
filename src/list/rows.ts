import type { ListQuery, ListRow, ListSection, ListView, SidebarMode, SidebarSelection } from "../api";

/** The row `id` in any section of `view`. */
export function findRow(view: ListView | undefined, id: string | null): ListRow | undefined {
  if (id === null) return undefined;
  for (const section of view?.sections ?? []) {
    const row = section.rows.find((candidate) => candidate.id === id);
    if (row) return row;
  }
  return undefined;
}

/** A section with the rows its folded folders leave showing. */
export interface ShownSection {
  section: ListSection;
  rows: ListRow[];
}

/** Hides the rows below each folded folder. */
export function unfoldedRows(rows: ListRow[], folded: Record<string, true>): ListRow[] {
  const shown: ListRow[] = [];
  let foldedAt: number | null = null;
  for (const row of rows) {
    if (foldedAt !== null && row.depth > foldedAt) continue;
    foldedAt = row.kind === "folder" && folded[row.id] ? row.depth : null;
    shown.push(row);
  }
  return shown;
}

export function shownSections(sections: ListSection[], folded: Record<string, true>): ShownSection[] {
  return sections.map((section) => ({ section, rows: unfoldedRows(section.rows, folded) }));
}

/** The rows ↑↓ and type-to-select move through: every shown row but folders. */
export function selectableRows(shown: ShownSection[]): ListRow[] {
  return shown.flatMap(({ rows }) => rows.filter((row) => row.kind !== "folder"));
}

/** The sidebar selection and the selected row after switching to `mode`: the row that stands for the selection in
 *  the new mode, and, when a group was selected, the group that holds it there; without a selected row the group
 *  the mode showed last (else the environment). */
export function modeSwitch(
  state: {
    sidebar: SidebarSelection;
    selected: string | null;
    selectedRow: ListRow | null;
    sidebarByMode: Partial<Record<SidebarMode, SidebarSelection>>;
  },
  mode: SidebarMode,
): { sidebar: SidebarSelection; selected: string | null } {
  const places = state.selectedRow?.id === state.selected ? state.selectedRow?.places : undefined;
  const selected = places ? ((mode === "files" ? places.file : places.item) ?? state.selected) : state.selected;
  if (state.sidebar.kind !== "group") return { sidebar: state.sidebar, selected };
  const key = places?.[mode];
  if (key) return { sidebar: { kind: "group", key }, selected };
  return { sidebar: (places ? null : state.sidebarByMode[mode]) ?? { kind: "environment" }, selected };
}

/** What the list asks Rust for. */
export function listQuery(state: {
  mode: SidebarMode;
  sidebar: SidebarSelection;
  search: string;
  everySessionOnly: boolean;
  sortByCost: boolean;
}): ListQuery {
  return {
    mode: state.mode,
    group: state.sidebar.kind === "group" ? state.sidebar.key : null,
    search: state.search.trim(),
    everySessionOnly: state.everySessionOnly,
    sortByCost: state.sortByCost,
  };
}

/** The first row after `from` whose name starts with `prefix` (ignoring case), wrapping; type-to-select. */
export function rowStartingWith(rows: ListRow[], prefix: string, from: number): ListRow | null {
  const wanted = prefix.toLowerCase();
  for (let step = 0; step < rows.length; step++) {
    const row = rows[(from + step) % rows.length];
    if (row.name.toLowerCase().startsWith(wanted)) return row;
  }
  return null;
}
