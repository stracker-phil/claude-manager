import { create } from "zustand";

/** The Sessions page's selection: a past session by its id, or `null` for the preview. Not kept across launches. */
interface SessionsState {
  session: string | null;
  select: (session: string | null) => void;
}

export const useSessions = create<SessionsState>()((set) => ({
  session: null,
  select: (session) => set({ session }),
}));
