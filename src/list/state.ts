import { create } from "zustand";
import type { Category, ListRow, SidebarMode, SidebarSelection, UiState } from "../api";
import { modeSwitch } from "./rows";

const ALL: SidebarSelection = { kind: "all" };

/** The main window's sidebar and list state; `savedPart` is what `ui.json` keeps. */
export interface ListState {
  /** `ui.json` has been read; the list asks Rust only after that. */
  restored: boolean;
  mode: SidebarMode;
  sidebar: SidebarSelection;
  selected: string | null;
  /** The selected row as the list shows it, for the detail and for following a mode switch. */
  selectedRow: ListRow | null;
  everySessionOnly: boolean;
  sortByCost: boolean;
  search: string;
  /** Counts up to ask the search field for the focus. */
  searchFocus: number;
  /** Folded folder rows of Files mode, by row id. */
  folded: Record<string, true>;
  /** The sidebar selection each mode showed last, for switching back without a selected row. */
  sidebarByMode: Partial<Record<SidebarMode, SidebarSelection>>;
  /** The donut's category whose rows stay bright; the list dims the others. Not saved. */
  highlight: Category | null;

  restore: (ui: UiState) => void;
  /** Sources / Types / Files; the selection stays and the sidebar selects the group that holds it. */
  setMode: (mode: SidebarMode) => void;
  /** The environment overview and the session preview show no item; All Items and a group keep the selection. */
  selectSidebar: (selection: SidebarSelection) => void;
  /** Types mode at the type with id `type`. */
  jumpToType: (type: string) => void;
  /** `mode` at `sidebar` (All Items or a group), keeping the selected row. */
  jumpTo: (mode: SidebarMode, sidebar: SidebarSelection) => void;
  /** The group keyed `key` of `mode` with no row selected, so the detail shows the group's summary. */
  showGroup: (mode: SidebarMode, key: string) => void;
  select: (row: ListRow | null) => void;
  /** The list took the selected row's latest data. */
  showSelected: (row: ListRow) => void;
  toggleEverySessionOnly: () => void;
  toggleSortByCost: () => void;
  setSearch: (search: string) => void;
  focusSearch: () => void;
  toggleFolded: (id: string) => void;
  toggleHighlight: (category: Category) => void;
}

/** All Items and the groups list rows to select; the environment and the session preview are pages. */
export function listsItems(sidebar: SidebarSelection): boolean {
  return sidebar.kind === "all" || sidebar.kind === "group";
}

/** The mode's sidebar selection remembered for switching back to it. */
function rememberSidebar(state: ListState): Partial<Record<SidebarMode, SidebarSelection>> {
  return { ...state.sidebarByMode, [state.mode]: state.sidebar };
}

export const useList = create<ListState>()((set, get) => ({
  restored: false,
  mode: "sources",
  sidebar: ALL,
  selected: null,
  selectedRow: null,
  everySessionOnly: false,
  sortByCost: false,
  search: "",
  searchFocus: 0,
  folded: {},
  sidebarByMode: {},
  highlight: null,

  restore: (ui) =>
    set({
      restored: true,
      mode: ui.sidebarMode,
      sidebar: ui.sidebarSelection,
      selected: ui.selected,
      everySessionOnly: ui.everySessionOnly,
      sortByCost: ui.sortByCost,
    }),
  setMode: (mode) => {
    const state = get();
    if (state.mode === mode) return;
    const sidebarByMode = rememberSidebar(state);
    set({ mode, sidebarByMode, ...modeSwitch({ ...state, sidebarByMode }, mode) });
  },
  selectSidebar: (sidebar) =>
    set(listsItems(sidebar) ? { sidebar } : { sidebar, selected: null, selectedRow: null }),
  jumpToType: (type) => get().jumpTo("types", { kind: "group", key: type }),
  jumpTo: (mode, sidebar) =>
    set((s) => ({
      mode,
      sidebar,
      sidebarByMode: rememberSidebar(s),
    })),
  showGroup: (mode, key) =>
    set((s) => ({
      mode,
      sidebar: { kind: "group", key },
      selected: null,
      selectedRow: null,
      sidebarByMode: rememberSidebar(s),
    })),
  select: (row) => set({ selected: row?.id ?? null, selectedRow: row }),
  showSelected: (row) => set({ selectedRow: row }),
  toggleEverySessionOnly: () => set((s) => ({ everySessionOnly: !s.everySessionOnly })),
  toggleSortByCost: () => set((s) => ({ sortByCost: !s.sortByCost })),
  setSearch: (search) => set({ search }),
  focusSearch: () => set((s) => ({ searchFocus: s.searchFocus + 1 })),
  toggleFolded: (id) =>
    set((s) => {
      const folded = { ...s.folded };
      if (folded[id]) delete folded[id];
      else folded[id] = true;
      return { folded };
    }),
  toggleHighlight: (category) => set((s) => ({ highlight: s.highlight === category ? null : category })),
}));

/** Puts the list back as `snapshot` had it: a selection change the editor refused, or one it then allowed. */
export function revertList(snapshot: ListState) {
  useList.setState(snapshot, true);
}

/** What `ui.json` keeps of the list state. */
export function savedPart(state: ListState, sidebarHidden: boolean): UiState {
  return {
    sidebarHidden,
    sidebarMode: state.mode,
    sidebarSelection: state.sidebar,
    selected: state.selected,
    everySessionOnly: state.everySessionOnly,
    sortByCost: state.sortByCost,
  };
}

const initialState = useList.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetList(patch: Partial<ListState> = {}) {
  useList.setState({ ...initialState, ...patch }, true);
}
