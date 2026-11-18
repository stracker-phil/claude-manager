import { useEffect } from "react";
import { api } from "../api";
import { LIST_FAMILIES } from "./listCommands";
import { MAIN_COMMANDS } from "./mainCommands";
import { registerCommands, registerFamilies, runPageCommand } from "./registry";
import { SETTINGS_COMMANDS } from "./settingsCommands";
import { useShortcutOverrides } from "./useShortcutOverrides";
import { useShortcuts } from "./useShortcuts";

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
      if (listening) void runPageCommand(id);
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
