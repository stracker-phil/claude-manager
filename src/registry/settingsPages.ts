/** The Settings pages in list order (ADR 0034); the window, the palette and the search read them from here. */
import { useSyncExternalStore } from "react";
import type { SettingsPage as BurrowSettingsPage } from "@burrow/ui";

export type { SettingsRow } from "@burrow/ui";

export interface SettingsPage extends BurrowSettingsPage {
  /** The heading the page is listed under (`GROUP_ORDER`). */
  group: string;
  /** Position inside its group; lower sorts first, ties break by title. */
  order: number;
}

/** The list's group order; any other group follows them, by name. */
const GROUP_ORDER = ["App", "System"];

const pages = new Map<string, SettingsPage>();
const listeners = new Set<() => void>();
let sorted: SettingsPage[] = [];

function groupRank(group: string): number {
  const index = GROUP_ORDER.indexOf(group);
  return index === -1 ? GROUP_ORDER.length : index;
}

/** By group (known groups first), then `order`, then title. */
function compareSettingsPages(a: SettingsPage, b: SettingsPage): number {
  return groupRank(a.group) - groupRank(b.group) || a.group.localeCompare(b.group) || a.order - b.order || a.title.localeCompare(b.title);
}

/** Adds a page, or replaces the one with the same id. */
export function registerSettingsPage(page: SettingsPage): void {
  pages.set(page.id, page);
  sorted = [...pages.values()].sort(compareSettingsPages);
  listeners.forEach((notify) => notify());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export const settingsPages = (): SettingsPage[] => sorted;

/** The pages, again when one is registered, so a page may register again after the window opened. */
export function useSettingsPages(): SettingsPage[] {
  return useSyncExternalStore(subscribe, settingsPages);
}
