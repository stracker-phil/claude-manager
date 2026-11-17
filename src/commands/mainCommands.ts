import { useStore } from "../state/store";
import { ITEM_COMMANDS } from "./itemCommands";
import { LIST_COMMANDS } from "./listCommands";
import type { PageCommand } from "./registry";

/** The main window's commands. All take their keys from the menus (`page:<id>`), so they carry no binding here. */
export const MAIN_COMMANDS: PageCommand[] = [
  { id: "view.toggleSidebar", title: "Toggle Sidebar", run: () => useStore.getState().toggleSidebar() },
  { id: "palette.open", title: "Command Palette", run: () => useStore.getState().setPaletteOpen(true) },
  ...LIST_COMMANDS,
  ...ITEM_COMMANDS,
];
