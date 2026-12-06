import { useAutosave } from "@burrow/ui";
import { useEffect, useRef } from "react";
import { api, type UiState } from "../api";
import { useStore } from "../state/store";
import { savedPart, useList } from "./state";

/** How long the window waits after the last change before saving it (the arrow keys change the selection
 *  quickly). */
const SAVE_DELAY_MS = 300;
/** Held arrow keys still save this often. */
const SAVE_MAX_WAIT_MS = 2000;

/** What `ui.json` would hold now. */
function current(): UiState {
  return savedPart(useList.getState(), useStore.getState().sidebarHidden);
}

/** Restores the main window's state from `ui.json` once, then saves each change to it. */
export function useUiStateSync() {
  const saved = useRef("");
  const { change } = useAutosave<UiState>({
    delayMs: SAVE_DELAY_MS,
    maxWaitMs: SAVE_MAX_WAIT_MS,
    save: async (ui) => {
      const text = JSON.stringify(ui);
      if (text === saved.current) return;
      await api.saveUiState(ui);
      saved.current = text;
    },
    onError: () => {},
  });

  useEffect(() => {
    let alive = true;
    const schedule = () => {
      if (useList.getState().restored) change(current());
    };
    void api
      .getUiState()
      .catch(() => null)
      .then((ui) => {
        if (!alive) return;
        if (ui) {
          useStore.setState({ sidebarHidden: ui.sidebarHidden });
          useList.getState().restore(ui);
        } else {
          useList.setState({ restored: true });
        }
        // What was read, or the defaults when nothing could be, needs no save.
        saved.current = JSON.stringify(current());
      });
    const stopList = useList.subscribe(schedule);
    const stopStore = useStore.subscribe((state, before) => {
      if (state.sidebarHidden !== before.sidebarHidden) schedule();
    });
    return () => {
      alive = false;
      stopList();
      stopStore();
    };
  }, [change]);
}
