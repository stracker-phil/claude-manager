import type { MenuEntry } from "@burrow/ui";
import type { ListRow } from "../api";
import { rowCommands, type RowCommandId } from "../commands/rowCommands";
import { useDetail } from "../detail/state";
import { takesNewFile } from "../operations/offers";
import { uninstallable } from "../operations/removal";

const FILE_ACTIONS: RowCommandId[] = ["item.revealInFinder", "item.copyPath"];
const TRANSFERS: RowCommandId[] = ["item.duplicate", "item.move", "item.rename", "item.convertToSkill"];

/** A row's right-click menu: its reading actions, then its operations. An operation Rust doesn't offer on the row
 *  keeps its slot, turned off. */
export function rowMenu(row: ListRow): MenuEntry[] {
  const folder = row.kind === "folder";
  // The keys act on the selected row, and a right-click never selects a folder.
  const entry = (id: RowCommandId) => rowCommands.menuItem(id, row, folder ? { keys: undefined } : {});
  const files = FILE_ACTIONS.map(entry);
  const showSource = { ...entry("item.showSource"), checked: useDetail.getState().showSource, toggle: true };
  const winner = row.winner ? [entry("item.showWinner")] : [];
  const reading: MenuEntry[] = folder ? files : [showSource, ...winner, "separator", ...files];

  const removal = { ...entry(uninstallable(row) ? "plugin.uninstall" : "item.remove"), danger: true };
  const itemOperations = row.operations?.length ? [...TRANSFERS.map(entry), removal] : [];
  const newFile = takesNewFile(row) ? [entry("file.new")] : [];
  const operations = [...itemOperations, ...newFile];
  return operations.length > 0 ? [...reading, "separator", ...operations] : reading;
}
