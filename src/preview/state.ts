import { create } from "zustand";

/** The session preview's folded blocks (block keys). The switches live in Rust (`preview_switches`), shared with the
 *  Preview menu and the palette. */
interface PreviewState {
  folded: string[];
  toggleFolded: (key: string) => void;
}

export const usePreview = create<PreviewState>()((set) => ({
  folded: [],
  toggleFolded: (key) =>
    set((s) => ({ folded: s.folded.includes(key) ? s.folded.filter((k) => k !== key) : [...s.folded, key] })),
}));

const initialState = usePreview.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetPreview(patch: Partial<PreviewState> = {}) {
  usePreview.setState({ ...initialState, ...patch }, true);
}
