import { create } from "zustand";

/** UI-only state of a window; data the page reads from Rust goes through TanStack Query (ADR 0014). */
export interface Store {
  sidebarHidden: boolean;
  toggleSidebar: () => void;

  /** The command palette (⌘K) is open. */
  paletteOpen: boolean;
  /** What the palette's field starts with: a prefix such as `@` for Go To (⌘P) or `:` for the projects (⌃⌘P). */
  paletteText: string;
  setPaletteOpen: (open: boolean, text?: string) => void;
}

export const useStore = create<Store>()((set) => ({
  sidebarHidden: false,
  toggleSidebar: () => set((s) => ({ sidebarHidden: !s.sidebarHidden })),

  paletteOpen: false,
  paletteText: "",
  setPaletteOpen: (paletteOpen, paletteText = "") => set({ paletteOpen, paletteText }),
}));

const initialState = useStore.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetStore(patch: Partial<Store> = {}) {
  useStore.setState({ ...initialState, ...patch }, true);
}

/** Opens the palette with `text` typed, such as a prefix (`@`, `:`). */
export function openPalette(text = "") {
  useStore.getState().setPaletteOpen(true, text);
}
