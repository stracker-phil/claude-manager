import { useEffect } from "react";
import { useSettings } from "../queries/useSettings";
import { setBindingOverrides } from "@burrow/ui";

/** Keeps the page keys on the owner's overrides from the settings. */
export function useShortcutOverrides() {
  const shortcuts = useSettings().data?.shortcuts;
  useEffect(() => {
    if (shortcuts) setBindingOverrides(shortcuts);
  }, [shortcuts]);
}
