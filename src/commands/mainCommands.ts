import { useStore } from "../state/store";
import type { PageCommand } from "./registry";

/** The main window's commands. Both take their keys from the View menu (`page:<id>`), so they carry no binding here. */
export const MAIN_COMMANDS: PageCommand[] = [
  { id: "view.toggleSidebar", title: "Toggle Sidebar", run: () => useStore.getState().toggleSidebar() },
  { id: "palette.open", title: "Command Palette", run: () => useStore.getState().setPaletteOpen(true) },
];
