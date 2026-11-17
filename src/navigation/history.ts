import { create } from "zustand";
import type { SidebarMode, SidebarSelection } from "../api";

/** Where the window was: the mode, the sidebar selection and the selected row. */
export interface Place {
  mode: SidebarMode;
  sidebar: SidebarSelection;
  selected: string | null;
}

/** The places before and after the current one; the nearest is last in `back` and last in `forward`. */
export interface History {
  back: Place[];
  current: Place | null;
  forward: Place[];
  /** When the current place was visited (ms), so a quick run of selections counts as one step. */
  visitedAt: number;
}

/** The history keeps at most this many places behind the current one. */
export const MAX_BACK = 100;
/** Selections within this long of the last one, in the same mode and sidebar group, replace it (↑↓ through the
 *  list is one step back, not one per row). */
export const SETTLE_MS = 800;

export const EMPTY_HISTORY: History = { back: [], current: null, forward: [], visitedAt: 0 };

function sameSidebar(a: SidebarSelection, b: SidebarSelection): boolean {
  return a.kind === b.kind && (a.kind !== "group" || (b.kind === "group" && a.key === b.key));
}

function samePlace(a: Place, b: Place): boolean {
  return a.mode === b.mode && a.selected === b.selected && sameSidebar(a.sidebar, b.sidebar);
}

/** The history after the window moved to `place` at `now`: the current place goes back and forward is gone,
 *  unless the move only changed the row a moment after the last one. */
export function visit(history: History, place: Place, now: number): History {
  const current = history.current;
  if (!current) return { ...history, current: place, visitedAt: now };
  if (samePlace(current, place)) return history;
  const quick = now - history.visitedAt < SETTLE_MS && current.mode === place.mode && sameSidebar(current.sidebar, place.sidebar);
  const back = quick ? history.back : [...history.back, current].slice(-MAX_BACK);
  return { back, current: place, forward: [], visitedAt: now };
}

/** One step back; null when there is nowhere to go. */
export function stepBack(history: History): History | null {
  const target = history.back.at(-1);
  if (!target || !history.current) return null;
  return { back: history.back.slice(0, -1), current: target, forward: [...history.forward, history.current], visitedAt: 0 };
}

/** One step forward; null when there is nowhere to go. */
export function stepForward(history: History): History | null {
  const target = history.forward.at(-1);
  if (!target || !history.current) return null;
  return { back: [...history.back, history.current], current: target, forward: history.forward.slice(0, -1), visitedAt: 0 };
}

/** The main window's back and forward history (⌘[ ⌘]); view state, so it lives in the page (ADR 0001). */
export const useHistory = create<History>()(() => EMPTY_HISTORY);

/** Restores the empty history; for tests and when another environment opens. */
export function resetHistory() {
  useHistory.setState(EMPTY_HISTORY, true);
}
