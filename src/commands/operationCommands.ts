import type { Operation } from "../api";
import { selectedRow } from "../detail/actions";
import { openNewFile, openNewItem, openTransfer } from "../operations/actions";
import { offers, takesNewFile } from "../operations/offers";
import { openPluginRemoval, openRemoval, removable, uninstallable, useRemoval } from "../operations/removal";
import { useOperations } from "../operations/state";
import type { PageCommand } from "./registry";

const noSheet = () => !useOperations.getState().sheet && !useRemoval.getState().review;

const COMMAND_IDS: Record<Operation, string> = {
  duplicate: "item.duplicate",
  move: "item.move",
  rename: "item.rename",
  convert: "item.convertToSkill",
};

/** The command that runs `operation` on the selected row. */
export const operationCommandId = (operation: Operation) => COMMAND_IDS[operation];

/** The command of `operation`: on while Rust offers it on the selected row. */
const transfer = (operation: Operation, title: string): PageCommand => ({
  id: COMMAND_IDS[operation],
  title,
  when: () => noSheet() && offers(selectedRow(), operation),
  run: () => openTransfer(operation),
});

/** File → New Item… and New File…, and the Item menu's operations on the selected item or file (their keys are
 *  menu accelerators). Rust says why one can't be done when it runs. */
export const OPERATION_COMMANDS: PageCommand[] = [
  { id: "item.new", title: "New Item…", when: noSheet, run: openNewItem },
  { id: "file.new", title: "New File…", when: () => noSheet() && takesNewFile(selectedRow()), run: () => openNewFile() },
  transfer("duplicate", "Duplicate"),
  transfer("move", "Move…"),
  transfer("rename", "Rename…"),
  transfer("convert", "Convert to Skill"),
  { id: "item.remove", title: "Remove…", when: () => noSheet() && removable(), run: () => openRemoval() },
  { id: "plugin.uninstall", title: "Uninstall Plugin…", when: () => noSheet() && uninstallable(), run: () => openPluginRemoval() },
];
