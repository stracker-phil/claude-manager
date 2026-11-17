import { api, type ItemDetail, type ListRow } from "../api";
import { openMenu, type MenuEntry } from "../components/menu";
import { useList } from "../list/state";
import { goToItem } from "../navigation/travel";
import { attempt } from "../state/attempt";
import { useStore } from "../state/store";
import { headingsAbove } from "./folding";
import { useDetail } from "./state";

/** The selected row while the list shows it (folders fold rather than select). */
export function selectedRow(): ListRow | null {
  const { selected, selectedRow: row } = useList.getState();
  return row && row.id === selected ? row : null;
}

/** Selects the item a shadowed row loses to. */
export function showWinner(row = selectedRow()) {
  if (row?.winner) goToItem(row.winner);
}

export function revealInFinder(row: ListRow) {
  void attempt(api.revealInFinder(row.id), "Could not show it in Finder");
}

export function copyPath(path: string) {
  navigator.clipboard.writeText(path).then(
    () => useStore.getState().toast("success", "Copied the path"),
    () => useStore.getState().toast("error", "Could not copy the path"),
  );
}

/** An action on a row's file, offered only when the row has a path. */
export interface PathAction {
  command: string;
  title: string;
  run: (row: ListRow, path: string) => void;
}

export const PATH_ACTIONS: PathAction[] = [
  { command: "item.revealInFinder", title: "Reveal in Finder", run: (row) => revealInFinder(row) },
  { command: "item.copyPath", title: "Copy Path", run: (_row, path) => copyPath(path) },
];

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

/** A row's right-click menu: its reading actions. Choosing Show Source selects the row first. */
export function rowMenu(row: ListRow): MenuEntry[] {
  const path = row.path;
  const fileActions: MenuEntry[] = PATH_ACTIONS.map((action) => ({
    text: action.title,
    enabled: !!path,
    run: () => path && action.run(row, path),
  }));
  if (row.kind === "folder") return fileActions;
  const showSource = useDetail.getState().showSource;
  const winner: MenuEntry[] = row.winner ? [{ text: "Go to Winning Item", run: () => showWinner(row) }] : [];
  return [{ text: "Show Source", checked: showSource, toggle: true, run: () => useDetail.getState().toggleSource() }, ...winner, "separator", ...fileActions];
}
