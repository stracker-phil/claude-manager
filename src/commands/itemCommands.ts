import { PATH_ACTIONS, selectedRow, showWinner } from "../detail/actions";
import { useDetail } from "../detail/state";
import type { PageCommand } from "./registry";

const readable = () => !!selectedRow();
const withPath = () => !!selectedRow()?.path;

/** The Item menu: reading actions on the selected row; their keys are menu accelerators. */
export const ITEM_COMMANDS: PageCommand[] = [
  { id: "item.outline", title: "Outline", when: readable, run: () => useDetail.getState().requestOutline() },
  { id: "item.showSource", title: "Show Source", when: readable, run: () => useDetail.getState().toggleSource() },
  { id: "item.showWinner", title: "Go to Winning Item", when: () => !!selectedRow()?.winner, run: showWinner },
  ...PATH_ACTIONS.map((action) => ({
    id: action.command,
    title: action.title,
    when: withPath,
    run: () => {
      const row = selectedRow();
      if (row?.path) action.run(row, row.path);
    },
  })),
];
