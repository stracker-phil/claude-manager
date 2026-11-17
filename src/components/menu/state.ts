import type { ReactNode } from "react";
import { create } from "zustand";

/** A row of a menu: runs `run` when chosen, or opens `items` as a submenu. */
export interface MenuItem {
  text: string;
  /** False greys the row out; it can't be chosen and the keys skip it. */
  enabled?: boolean;
  /** Makes the row a choice; true shows the check. */
  checked?: boolean;
  /** With `checked`: an on/off switch rather than one choice of a group. */
  toggle?: boolean;
  /** Before the text: a line icon. */
  icon?: ReactNode;
  /** At the right: a short hint or a key. */
  hint?: string;
  /** Levels to move the row in by, e.g. a sub-heading in the Outline. */
  indent?: number;
  /** A destructive action, in red. */
  danger?: boolean;
  run?: () => void;
  items?: MenuEntry[];
}

/** A row, a separator line, or a caps caption that starts a group of rows. */
export type MenuEntry = MenuItem | "separator" | { caption: string };

/** Where a menu opens: at a point (a right-click) or under an element (a button, which also gets the focus back). */
export type MenuAt = { x: number; y: number } | HTMLElement;

export interface OpenMenu {
  /** Tells menus apart, so a new one starts fresh. */
  id: number;
  entries: MenuEntry[];
  at: MenuAt;
  /** Its accessible name. */
  label: string;
  /** Where the focus goes back to when it closes. */
  opener: HTMLElement | null;
  /** A search field's placeholder: the menu opens with the field focused and narrows its rows as you type. */
  search?: string;
}

export interface MenuOptions {
  search?: string;
}

interface MenuState {
  menu: OpenMenu | null;
  /** Shows a menu, replacing an open one; opening it again on the same element closes it. */
  openMenu: (entries: MenuEntry[], at: MenuAt, label?: string, options?: MenuOptions) => void;
  closeMenu: () => void;
}

let opened = 0;

/** The window's one open menu (ADR 0030: menus are drawn in the page). */
export const useMenu = create<MenuState>()((set, get) => ({
  menu: null,
  openMenu: (entries, at, label = "Menu", options = {}) => {
    if (at instanceof HTMLElement && get().menu?.at === at) return set({ menu: null });
    const focused = document.activeElement;
    const opener = at instanceof HTMLElement ? at : focused instanceof HTMLElement && focused !== document.body ? focused : null;
    opened += 1;
    set({ menu: { id: opened, entries, at, label, opener, search: options.search } });
  },
  closeMenu: () => set({ menu: null }),
}));
