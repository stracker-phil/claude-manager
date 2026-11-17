import { create } from "zustand";

/** The detail pane's reading state; UI only. */
export interface DetailState {
  /** Folded headings by row id, then heading id. */
  folded: Record<string, Record<string, true>>;
  /** The raw file instead of the rendered view (Show Source). */
  showSource: boolean;
  /** Counts up with the heading to scroll to, so asking for the same one again scrolls again. */
  scrollRequest: { id: string; count: number } | null;
  /** Counts up each time the Item menu asks for the Outline; the detail strip opens it under its button. */
  outlineRequest: number;

  toggleFold: (row: string, heading: string) => void;
  /** Unfolds `headings` of `row`, so what they hide shows. */
  unfold: (row: string, headings: string[]) => void;
  toggleSource: () => void;
  scrollTo: (heading: string) => void;
  requestOutline: () => void;
}

export const useDetail = create<DetailState>()((set) => ({
  folded: {},
  showSource: false,
  scrollRequest: null,
  outlineRequest: 0,

  toggleFold: (row, heading) =>
    set((s) => {
      const folds = { ...s.folded[row] };
      if (folds[heading]) delete folds[heading];
      else folds[heading] = true;
      return { folded: { ...s.folded, [row]: folds } };
    }),
  unfold: (row, headings) =>
    set((s) => {
      const folds = { ...s.folded[row] };
      for (const heading of headings) delete folds[heading];
      return { folded: { ...s.folded, [row]: folds } };
    }),
  toggleSource: () => set((s) => ({ showSource: !s.showSource })),
  scrollTo: (heading) => set((s) => ({ scrollRequest: { id: heading, count: (s.scrollRequest?.count ?? 0) + 1 } })),
  requestOutline: () => set((s) => ({ outlineRequest: s.outlineRequest + 1 })),
}));

const initialState = useDetail.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetDetail(patch: Partial<DetailState> = {}) {
  useDetail.setState({ ...initialState, ...patch }, true);
}
