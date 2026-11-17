import { openPalette, useStore } from "../state/store";
import { EDIT_COMMANDS } from "./editCommands";
import { HISTORY_COMMANDS } from "./historyCommands";
import { ITEM_COMMANDS } from "./itemCommands";
import { LIST_COMMANDS } from "./listCommands";
import { NAVIGATION_COMMANDS } from "./navigationCommands";
import { OPERATION_COMMANDS } from "./operationCommands";
import type { PageCommand } from "./registry";

/** The main window's commands. All take their keys from the menus (`page:<id>`), so they carry no binding here. */
export const MAIN_COMMANDS: PageCommand[] = [
  { id: "view.toggleSidebar", title: "Toggle Sidebar", run: () => useStore.getState().toggleSidebar() },
  { id: "palette.open", title: "Command Palette", run: () => openPalette() },
  ...NAVIGATION_COMMANDS,
  ...LIST_COMMANDS,
  ...EDIT_COMMANDS,
  ...HISTORY_COMMANDS,
  ...OPERATION_COMMANDS,
  ...ITEM_COMMANDS,
];
