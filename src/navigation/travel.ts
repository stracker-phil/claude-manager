import type { RowTarget, SidebarMode, SidebarSelection } from "../api";
import { startEditing } from "../editing/actions";
import { useList, type ListState } from "../list/state";
import { stepBack, stepForward, useHistory, type History, type Place } from "./history";

/** The window's place now. */
export function currentPlace(): Place {
  const { mode, sidebar, selected } = useList.getState();
  return { mode, sidebar, selected };
}

/** The list moved to `place`; the selected row stays only when it is still the one selected, and the sidebar
 *  selection left behind is kept for its mode. */
function listStateFor(place: Place, current: ListState): Partial<ListState> {
  return {
    mode: place.mode,
    sidebar: place.sidebar,
    selected: place.selected,
    selectedRow: current.selectedRow?.id === place.selected ? current.selectedRow : null,
    sidebarByMode: { ...current.sidebarByMode, [current.mode]: current.sidebar },
  };
}

/** Shows `place`; the history already holds it as the current place, so recording it changes nothing. */
function show(next: History) {
  useHistory.setState(next, true);
  const place = next.current;
  if (!place) return;
  useList.setState((s) => listStateFor(place, s));
}

/** Back (⌘[): the place before; nothing when there is none. */
export function goBack() {
  const next = stepBack(useHistory.getState());
  if (next) show(next);
}

/** Forward (⌘]): the place left by going back; nothing when there is none. */
export function goForward() {
  const next = stepForward(useHistory.getState());
  if (next) show(next);
}

export const canGoBack = (history: History) => history.back.length > 0;
export const canGoForward = (history: History) => history.forward.length > 0;

/** Where Go To shows `item` from `place`: in the same mode (Files mode has no row for a connector, so it falls back
 *  to Sources), under the group that holds it when a group is selected, else beside the environment or the session
 *  preview, which list everything. */
export function goToPlace(place: Place, item: RowTarget): Place {
  const mode: SidebarMode = place.mode === "files" && !item.places.file ? "sources" : place.mode;
  const selected = (mode === "files" ? item.places.file : item.places.item) ?? item.id;
  return { mode, sidebar: sidebarFor(place, mode, item.places[mode]), selected };
}

/** The group that holds the item (`key`) when a group is selected or the mode changes, else the environment;
 *  otherwise the sidebar stays. */
function sidebarFor(place: Place, mode: SidebarMode, key: string | null): SidebarSelection {
  if (place.sidebar.kind !== "group" && place.mode === mode) return place.sidebar;
  return key ? { kind: "group", key } : { kind: "environment" };
}

/** Go To: selects `item` keeping the mode, or in `mode` when given (`claude-manager file`); clears the search and
 *  turns Every Session Only off when they would hide it. The move is one step in the history. */
export function goToItem(item: RowTarget, mode?: SidebarMode | null) {
  const from = currentPlace();
  const place = goToPlace(mode ? { ...from, mode } : from, item);
  useHistory.setState({ visitedAt: 0 });
  useList.setState((s) => ({
    ...listStateFor(place, s),
    selectedRow: null,
    search: "",
    everySessionOnly: s.everySessionOnly && item.everySession,
  }));
}

/** `claude-manager item` and `file`: selects `target` as Go To does, in `mode` when given; `edit` then opens the
 *  editor on the row selected. */
export function selectFromLaunch(target: RowTarget, mode: SidebarMode | null, edit: boolean) {
  afterRestore(() => {
    goToItem(target, mode);
    const { selected } = useList.getState();
    if (edit && selected) void startEditing(selected);
  });
}

/** Runs `run` once the saved window state is restored, which would otherwise replace the selection. */
function afterRestore(run: () => void) {
  if (useList.getState().restored) return run();
  const stop = useList.subscribe((state) => {
    if (!state.restored) return;
    stop();
    run();
  });
}
