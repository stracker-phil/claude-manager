import { useEffect } from "react";
import { api } from "../api";
import { useStore } from "../state/store";
import { savedPart, useList } from "./state";

/** How long the window waits after the last change before saving it (the arrow keys change the selection
 *  quickly). */
const SAVE_DELAY_MS = 300;

/** What `ui.json` would hold now, as text to compare. */
function snapshot(sidebarHidden: boolean): string {
  return JSON.stringify(savedPart(useList.getState(), sidebarHidden));
}

/** Restores the main window's state from `ui.json` once, then saves each change to it. */
export function useUiStateSync() {
  useEffect(() => {
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let saved = "";
    const save = () => {
      const sidebarHidden = useStore.getState().sidebarHidden;
      const text = snapshot(sidebarHidden);
      if (text === saved) return;
      saved = text;
      void api.saveUiState(savedPart(useList.getState(), sidebarHidden)).catch(() => {});
    };
    const schedule = () => {
      if (!useList.getState().restored) return;
      clearTimeout(timer);
      timer = setTimeout(save, SAVE_DELAY_MS);
    };
    void api
      .getUiState()
      .catch(() => null)
      .then((ui) => {
        if (!alive) return;
        if (ui) {
          useStore.setState({ sidebarHidden: ui.sidebarHidden });
          useList.getState().restore(ui);
          saved = snapshot(ui.sidebarHidden);
        } else {
          useList.setState({ restored: true });
        }
      });
    const stopList = useList.subscribe(schedule);
    const stopStore = useStore.subscribe((state, before) => {
      if (state.sidebarHidden !== before.sidebarHidden) schedule();
    });
    return () => {
      alive = false;
      clearTimeout(timer);
      stopList();
      stopStore();
    };
  }, []);
}
