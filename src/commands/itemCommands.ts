import { selectedRow } from "../detail/actions";
import { useDetail } from "../detail/state";
import { hasIssues, useIssues } from "../issues/state";
import { openNewItem } from "../operations/actions";
import type { PageCommand } from "./registry";
import { noSheet, ROW_COMMANDS } from "./rowCommands";

/** File → New Item… and New File…, and the Item menu's reading actions and operations. */
export const ITEM_COMMANDS: PageCommand[] = [
  { id: "item.new", title: "New Item…", when: noSheet, run: openNewItem },
  { id: "item.outline", title: "Outline", when: () => !!selectedRow(), run: () => useDetail.getState().requestOutline() },
  { id: "item.nextIssue", title: "Next Issue", when: () => hasIssues(selectedRow()?.id), run: () => useIssues.getState().next() },
  ...ROW_COMMANDS,
];
