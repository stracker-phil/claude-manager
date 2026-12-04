import { setMenuKeys } from "@burrow/ui";
import { useEffect } from "react";
import { useMenuShortcuts } from "../queries/useMenuShortcuts";

/** Hands the native menu's keys to Burrow, so `withKey`, `useBindingLabel` and `data-command` tooltips name
 *  them (ADR 0029). */
export function useMenuKeys() {
  const { data: shortcuts } = useMenuShortcuts();
  useEffect(() => {
    if (shortcuts) setMenuKeys(Object.fromEntries(shortcuts.map((shortcut) => [shortcut.command, shortcut.key])));
  }, [shortcuts]);
}
