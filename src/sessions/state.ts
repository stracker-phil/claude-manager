import { create } from "zustand";
import type { DetailLevel } from "../api";

/** The Sessions page's selection: a past session by its id, or `null` for the preview; and the reader's detail
 *  level. Not kept across launches. */
interface SessionsState {
  session: string | null;
  level: DetailLevel;
  select: (session: string | null) => void;
  setLevel: (level: DetailLevel) => void;
}

export const useSessions = create<SessionsState>()((set) => ({
  session: null,
  level: "story",
  select: (session) => set({ session }),
  setLevel: (level) => set({ level }),
}));
