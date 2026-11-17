import { selectedRow } from "../detail/actions";
import { isEditing, useEditor } from "../editing/state";
import { hasHistory, openHistory } from "../history/actions";
import { useHistory } from "../history/state";
import type { PageCommand } from "./registry";

/** Item → Show History… (a menu item without a key): on while a file's row is read, not edited. */
export const HISTORY_COMMANDS: PageCommand[] = [
  {
    id: "item.history",
    title: "Show History…",
    when: () => {
      const row = selectedRow();
      return hasHistory(row) && !isEditing(useEditor.getState(), row.id) && !useHistory.getState().file;
    },
    run: () => openHistory(),
  },
];
