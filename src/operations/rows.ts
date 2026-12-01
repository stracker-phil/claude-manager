import type { ListRow, Operation } from "../api";
import { OPERATION_COMMANDS, operationCommandId } from "../commands/operationCommands";
import type { MenuEntry } from "../components/menu";
import { openNewFile, openTransfer } from "./actions";
import { offers, takesNewFile } from "./offers";
import { openPluginRemoval, openRemoval, removable, uninstallable } from "./removal";

/** The menu's item operations, each in its slot; one Rust doesn't offer on the row stays, turned off. */
const MENU_OPERATIONS: Operation[] = ["duplicate", "move", "rename", "convert"];

const titleOf = (id: string) => OPERATION_COMMANDS.find((command) => command.id === id)?.title ?? id;

/** The operations a row's right-click menu adds below its reading actions. */
export function operationEntries(row: ListRow): MenuEntry[] {
  const transfers: MenuEntry[] = row.operations?.length
    ? MENU_OPERATIONS.map((operation) => ({
        text: titleOf(operationCommandId(operation)),
        enabled: offers(row, operation),
        run: () => void openTransfer(operation, row.id),
      }))
    : [];
  const remove: MenuEntry[] = !row.operations?.length
    ? []
    : uninstallable(row)
      ? [{ text: titleOf("plugin.uninstall"), danger: true, run: () => void openPluginRemoval(row.plugin) }]
      : [{ text: titleOf("item.remove"), enabled: removable(row), danger: true, run: () => void openRemoval(row.id) }];
  const newFile: MenuEntry[] = takesNewFile(row) ? [{ text: titleOf("file.new"), run: () => void openNewFile(row.id) }] : [];
  const entries = [...transfers, ...remove, ...newFile];
  return entries.length > 0 ? ["separator", ...entries] : [];
}
