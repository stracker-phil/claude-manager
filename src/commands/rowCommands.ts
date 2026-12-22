import { itemCommands, type ItemCommand } from "@burrow/ui";
import type { ListRow, Operation } from "../api";
import { copyPath, revealInFinder, selectedRow, showWinner } from "../detail/actions";
import { useDetail } from "../detail/state";
import { openNewFile, openTransfer } from "../operations/actions";
import { offers, takesNewFile } from "../operations/offers";
import { openPluginRemoval, openRemoval, removable, uninstallable, useRemoval } from "../operations/removal";
import { useOperations } from "../operations/state";

export type RowCommandId =
  | "file.new"
  | "item.duplicate"
  | "item.move"
  | "item.rename"
  | "item.convertToSkill"
  | "item.remove"
  | "plugin.uninstall"
  | "item.showSource"
  | "item.showWinner"
  | "item.revealInFinder"
  | "item.copyPath";

export const noSheet = () => !useOperations.getState().sheet && !useRemoval.getState().review;

const transfer = (operation: Operation, title: string): ItemCommand<ListRow> => ({
  title,
  when: (row) => noSheet() && offers(row, operation),
  run: (row) => openTransfer(operation, row.id),
});

/** What can be done to one list row; Rust says why an operation can't be done when it runs. */
const TABLE: Record<RowCommandId, ItemCommand<ListRow>> = {
  "file.new": { title: "New File…", when: (row) => noSheet() && takesNewFile(row), run: (row) => openNewFile(row.id) },
  "item.duplicate": transfer("duplicate", "Duplicate"),
  "item.move": transfer("move", "Move…"),
  "item.rename": transfer("rename", "Rename…"),
  "item.convertToSkill": transfer("convert", "Convert to Skill"),
  "item.remove": { title: "Remove…", when: (row) => noSheet() && removable(row), run: (row) => openRemoval(row.id) },
  "plugin.uninstall": { title: "Uninstall Plugin…", when: (row) => noSheet() && uninstallable(row), run: (row) => openPluginRemoval(row.plugin) },
  "item.showSource": { title: "Show Source", run: () => useDetail.getState().toggleSource() },
  "item.showWinner": { title: "Go to Winning Item", when: (row) => !!row.winner, run: showWinner },
  "item.revealInFinder": { title: "Reveal in Finder", when: (row) => !!row.path, run: revealInFinder },
  "item.copyPath": { title: "Copy Path", when: (row) => !!row.path, run: copyPath },
};

export const rowCommands = itemCommands(TABLE);

/** The Item menu's commands on the selected row; their keys are menu accelerators. */
export const ROW_COMMANDS = rowCommands.pageCommands(selectedRow);

export const rowCommandTitle = (id: RowCommandId) => TABLE[id].title;
