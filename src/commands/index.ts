import { installPageKeys, runVia } from "@burrow/ui";
import { useEffect } from "react";
import { api } from "../api";
import { LIST_FAMILIES } from "./listCommands";
import { MAIN_COMMANDS } from "./mainCommands";
import { registerFamilies, registerRecorded, runMenuCommand } from "./registry";
import { SETTINGS_COMMANDS } from "./settingsCommands";
import { useMenuKeys } from "./useMenuKeys";
import { useShortcutOverrides } from "./useShortcutOverrides";

/** Installs the main window's page commands: registers them, routes their keys (with the owner's overrides), runs
 *  the menus' `page:<id>` items (`page_command`) and hands the menus' keys to the tooltips. */
export function useMainCommands() {
  useShortcutOverrides();
  useMenuKeys();
  useEffect(installPageKeys, []);
  useEffect(() => {
    const unregister = registerRecorded(MAIN_COMMANDS);
    const unregisterFamilies = registerFamilies(LIST_FAMILIES);
    let listening = true;
    const stopListening = api.on("page_command", (id) => {
      // The menus' `page:` items: Rust leaves recording them to the page.
      if (listening) runVia("menu", () => runMenuCommand(id));
    });
    return () => {
      listening = false;
      void stopListening.then((stop) => stop());
      unregisterFamilies();
      unregister();
    };
  }, []);
}

/** Installs the Settings window's page commands and routes their keys. */
export function useSettingsCommands() {
  useShortcutOverrides();
  useEffect(installPageKeys, []);
  useEffect(() => registerRecorded(SETTINGS_COMMANDS), []);
}
