import { create } from "zustand";
import type { FileDiff, HistoryEntry, PlanView } from "../api";

/** The file whose history shows. */
export interface HistoryFile {
  path: string;
  name: string;
}

/** A file's history, Show Changes and the review of a revert; UI only. Rust lists the entries, compares and plans. */
export interface HistoryState {
  file: HistoryFile | null;
  /** Show Changes: the entry and what the file held before it compared with now; the list waits behind it. */
  changes: { entry: HistoryEntry; diff: FileDiff } | null;
  /** The revert's plan the review shows. */
  review: PlanView | null;
  /** A comparison or plan is being made, or a revert applied. */
  busy: boolean;

  open: (file: HistoryFile) => void;
  showChanges: (entry: HistoryEntry, diff: FileDiff) => void;
  showReview: (plan: PlanView) => void;
  /** One step back: from the review to what opened it, from Show Changes to the list. */
  back: () => void;
  /** Straight back to the list, from the review or Show Changes. */
  toList: () => void;
  setBusy: (busy: boolean) => void;
  close: () => void;
}

export const useHistory = create<HistoryState>()((set) => ({
  file: null,
  changes: null,
  review: null,
  busy: false,

  open: (file) => set({ file, changes: null, review: null, busy: false }),
  showChanges: (entry, diff) => set({ changes: { entry, diff } }),
  showReview: (review) => set({ review }),
  back: () => set((s) => (s.review ? { review: null } : { changes: null })),
  toList: () => set({ changes: null, review: null }),
  setBusy: (busy) => set({ busy }),
  close: () => set({ file: null, changes: null, review: null, busy: false }),
}));

const initialState = useHistory.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetHistory(patch: Partial<HistoryState> = {}) {
  useHistory.setState({ ...initialState, ...patch }, true);
}
