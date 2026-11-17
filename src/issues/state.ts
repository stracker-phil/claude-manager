import { create } from "zustand";
import type { Issue } from "../api";

/** The shown item's issues and where Next Issue is; UI only. Rust finds the issues, the shown view publishes them. */
export interface IssuesState {
  /** The row whose issues these are; `null` while no item shows. */
  row: string | null;
  issues: Issue[];
  /** The issue Next Issue went to last; -1 before the first. */
  index: number;
  /** Counts up with each Next Issue, so going to the same issue again shows it again. */
  request: { issue: Issue; count: number } | null;

  /** The view showing `row` says what its issues are now; another row starts over. */
  publish: (row: string | null, issues: Issue[]) => void;
  /** Goes to the next issue, after the last one back to the first. */
  next: () => void;
}

export const useIssues = create<IssuesState>()((set) => ({
  row: null,
  issues: [],
  index: -1,
  request: null,

  publish: (row, issues) =>
    set((s) => {
      if (row !== s.row) return { row, issues, index: -1, request: null };
      return { issues, index: Math.min(s.index, issues.length - 1) };
    }),
  next: () =>
    set((s) => {
      if (s.issues.length === 0) return {};
      const index = (s.index + 1) % s.issues.length;
      return { index, request: { issue: s.issues[index], count: (s.request?.count ?? 0) + 1 } };
    }),
}));

/** The row `id` is shown with issues. */
export function hasIssues(id: string | undefined): boolean {
  const { row, issues } = useIssues.getState();
  return !!id && row === id && issues.length > 0;
}

const initialState = useIssues.getState();

/** Restores the initial state, then applies `patch`; for tests. */
export function resetIssues(patch: Partial<IssuesState> = {}) {
  useIssues.setState({ ...initialState, ...patch }, true);
}
