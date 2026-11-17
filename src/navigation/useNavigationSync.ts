import { useEffect } from "react";
import { api } from "../api";
import { useList } from "../list/state";
import { resetHistory, useHistory, visit } from "./history";
import { currentPlace } from "./travel";

/** How long an item has to stay selected to count as opened (↑↓ passes rows by). */
const OPENED_AFTER_MS = 500;

/** The item the selected row stands for, once the list has shown it. */
function openedItem(): string | null {
  const { selected, selectedRow } = useList.getState();
  return selectedRow && selectedRow.id === selected ? selectedRow.places.item : null;
}

/** Records the main window's moves in the history, tells Rust which item was opened (Go To lists it first) and
 *  starts a fresh history when another environment opens. */
export function useNavigationSync() {
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let noted: string | null = null;
    const record = () => {
      if (!useList.getState().restored) return;
      useHistory.setState((history) => visit(history, currentPlace(), Date.now()), true);
      const item = openedItem();
      if (item === noted) return;
      clearTimeout(timer);
      timer = setTimeout(() => {
        const settled = openedItem();
        if (!settled || settled === noted) return;
        noted = settled;
        void api.noteItemOpened(settled).catch(() => {});
      }, OPENED_AFTER_MS);
    };
    record();
    const stopList = useList.subscribe(record);
    const stopEvents = api.on("environment_changed", (change) => {
      if (change !== "selection") return;
      noted = null;
      resetHistory();
      useHistory.setState(visit(useHistory.getState(), currentPlace(), Date.now()), true);
    });
    return () => {
      clearTimeout(timer);
      stopList();
      void stopEvents.then((stop) => stop());
    };
  }, []);
}
