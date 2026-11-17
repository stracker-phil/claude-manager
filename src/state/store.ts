import { create } from "zustand";
import { api } from "../api";

export interface Toast {
  id: number;
  kind: "error" | "info" | "success";
  message: string;
  /** How many times the same message was reported while it was showing. */
  count: number;
  /** A button in the toast, e.g. Show; running it dismisses the toast. */
  action?: ToastAction;
}

export interface ToastAction {
  label: string;
  run: () => void;
  /** Overrides how long the toast stays. */
  ttlMs?: number;
}

/** The one question shown at a time; asking another answers this one with false. */
export interface Confirmation {
  title: string;
  text: string;
  /** The destructive button's label, e.g. "Discard". */
  action: string;
  answer: (confirmed: boolean) => void;
}

/** UI-only state of a window; data the page reads from Rust goes through TanStack Query (ADR 0014). */
export interface Store {
  sidebarHidden: boolean;
  toggleSidebar: () => void;

  /** The command palette (⌘K) is open. */
  paletteOpen: boolean;
  /** What the palette's field starts with: a prefix such as `@` for Go To (⌘P) or `:` for the projects (⌃⌘P). */
  paletteText: string;
  setPaletteOpen: (open: boolean, text?: string) => void;

  toasts: Toast[];
  toast: (kind: Toast["kind"], message: string, action?: ToastAction) => void;
  dismissToast: (id: number) => void;

  confirmation: Confirmation | null;
  /** Shows the sheet; resolves true when the owner confirms, false on Cancel or Escape. */
  confirm: (question: Omit<Confirmation, "answer">) => Promise<boolean>;
}

const MAX_TOASTS = 5;
let nextToastId = 1;

export const useStore = create<Store>()((set, get) => ({
  sidebarHidden: false,
  toggleSidebar: () => set((s) => ({ sidebarHidden: !s.sidebarHidden })),

  paletteOpen: false,
  paletteText: "",
  setPaletteOpen: (paletteOpen, paletteText = "") => set({ paletteOpen, paletteText }),

  toasts: [],
  toast(kind, message, action) {
    if (kind === "error") void api.logError(message).catch(() => {});
    const same = get().toasts.find((t) => t.kind === kind && t.message === message);
    if (same) {
      set((s) => ({ toasts: s.toasts.map((t) => (t.id === same.id ? { ...t, count: t.count + 1 } : t)) }));
      return;
    }
    const id = nextToastId++;
    set((s) => ({ toasts: [...s.toasts, { id, kind, message, count: 1, action }].slice(-MAX_TOASTS) }));
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  confirmation: null,
  confirm: (question) =>
    new Promise<boolean>((resolve) => {
      get().confirmation?.answer(false);
      set({
        confirmation: {
          ...question,
          answer: (confirmed) => {
            set({ confirmation: null });
            resolve(confirmed);
          },
        },
      });
    }),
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
