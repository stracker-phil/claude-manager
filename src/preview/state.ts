import { create } from "zustand";

/** The session preview's switched-off layers (source keys). Transient: nothing is written and nothing is saved. */
interface PreviewState {
  off: string[];
  toggleLayer: (key: string) => void;
  turnAllOn: () => void;
}

export const usePreview = create<PreviewState>()((set) => ({
  off: [],
  toggleLayer: (key) => set((s) => ({ off: s.off.includes(key) ? s.off.filter((k) => k !== key) : [...s.off, key] })),
  turnAllOn: () => set({ off: [] }),
}));

const initialState = usePreview.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetPreview(patch: Partial<PreviewState> = {}) {
  usePreview.setState({ ...initialState, ...patch }, true);
}
