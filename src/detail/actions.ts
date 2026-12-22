import { api, type ItemDetail, type ListRow } from "../api";
import { copyWithToast, openMenu, type MenuEntry } from "@burrow/ui";
import { useList } from "../list/state";
import { goToItem } from "../navigation/travel";
import { headingsAbove } from "./folding";
import { useDetail } from "./state";
import { attempt } from "../lib/feedback";

/** The selected row while the list shows it (folders fold rather than select). */
export function selectedRow(): ListRow | null {
  const { selected, selectedRow: row } = useList.getState();
  return row && row.id === selected ? row : null;
}

/** Selects the item a shadowed row loses to. */
export function showWinner(row: ListRow) {
  if (row.winner) goToItem(row.winner);
}

export function revealInFinder(row: ListRow) {
  void attempt(api.revealInFinder(row.id), "Could not show it in Finder");
}

export function copyPath(row: ListRow) {
  if (row.path) void copyWithToast(row.path, "Copied the path", "Could not copy the path");
}

/** The Outline's rows: each heading, moved in by its level; choosing one unfolds what hides it and scrolls to it. */
export function outlineEntries(detail: ItemDetail): MenuEntry[] {
  const top = Math.min(...detail.outline.map((entry) => entry.level));
  return detail.outline.map((entry) => ({
    text: entry.text,
    indent: entry.level - top,
    run: () => {
      const state = useDetail.getState();
      if (state.showSource) state.toggleSource();
      state.unfold(detail.id, headingsAbove(detail.body, entry.id));
      state.scrollTo(entry.id);
    },
  }));
}

/** Opens the Outline under `button`; a long one gets a search field. */
export function openOutline(button: HTMLElement, detail: ItemDetail) {
  openMenu(outlineEntries(detail), button, "Outline", detail.outline.length > 12 ? { search: "Find a heading" } : undefined);
}
