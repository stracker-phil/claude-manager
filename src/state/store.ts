import { create } from "zustand";

/** UI-only state of a window; data the page reads from Rust goes through TanStack Query (ADR 0014). */
export type Store = {
  /** The message of the last launch that failed (`claude-manager` handed over an error), until the next one. */
  launchError: string | null;
  setLaunchError: (message: string | null) => void;
};

export const useStore = create<Store>()((set) => ({
  launchError: null,
  setLaunchError: (launchError) => set({ launchError }),
}));
