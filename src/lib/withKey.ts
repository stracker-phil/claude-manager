import type { MenuShortcut } from "../api";
import { bindingLabel } from "../commands/registry";

/** The command's current key, as the menus show it. */
export function shortcutLabel(shortcuts: MenuShortcut[] | undefined, command: string): string | undefined {
  const key = shortcuts?.find((shortcut) => shortcut.command === command)?.key;
  return key ? bindingLabel(key) : undefined;
}

/** `label (⌘[)`: a tooltip ends with the command's current key (ADR 0029). */
export function withKey(shortcuts: MenuShortcut[] | undefined, label: string, command: string): string {
  const key = shortcutLabel(shortcuts, command);
  return key ? `${label} (${key})` : label;
}
