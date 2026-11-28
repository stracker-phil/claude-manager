import { useEffect } from "react";
import { api } from "../api";
import { LIST_FAMILIES } from "./listCommands";
import { MAIN_COMMANDS } from "./mainCommands";
import { ASKS_OVER_LAYERS } from "./editCommands";
import { layerIsOpen, registerCommands, registerFamilies, runPageCommand } from "./registry";
import { SETTINGS_COMMANDS } from "./settingsCommands";
import { useShortcutOverrides } from "./useShortcutOverrides";
import { useShortcuts } from "./useShortcuts";

/** Runs a menu item's or Rust's `page:<id>` command, but not behind an open sheet, palette or menu, whose window
 *  it would reach past (as a menu accelerator does); Rust's questions about unsaved changes ask in a sheet of their own. */
function runMenuCommand(id: string): boolean {
  if (layerIsOpen() && !ASKS_OVER_LAYERS.has(id)) return false;
  return runPageCommand(id);
}

/** Installs the main window's page commands: registers them, routes their keys (with the owner's overrides) and
 *  runs the menus' `page:<id>` items (`page_command`). */
export function useMainCommands() {
  useShortcuts();
  useShortcutOverrides();
  useEffect(() => {
    registerCommands(MAIN_COMMANDS);
    registerFamilies(LIST_FAMILIES);
    let listening = true;
    const stopListening = api.on("page_command", (id) => {
      if (listening) void runMenuCommand(id);
    });
    return () => {
      listening = false;
      void stopListening.then((stop) => stop());
    };
  }, []);
}

/** Installs the Settings window's page commands and routes their keys. */
export function useSettingsCommands() {
  useShortcuts();
  useShortcutOverrides();
  useEffect(() => registerCommands(SETTINGS_COMMANDS), []);
}
