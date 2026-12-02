import { focusSettingsSearch } from "../settings/SettingsWindow";
import { closeWindow } from "./closeWindow";
import { isTextInput, overlayTakesKeys } from "@burrow/ui";
import type { PageCommand } from "./registry";

/** Escape leaves a text field or an open layer first. */
const escapeIsFree = () => !isTextInput(document.activeElement) && !overlayTakesKeys();

/** The Settings window's own keys; ⌘W is the File menu's Close Window. */
export const SETTINGS_COMMANDS: PageCommand[] = [
  { id: "settings.close", title: "Close Settings", defaultBinding: "Escape", when: escapeIsFree, run: closeWindow },
  { id: "settings.search", title: "Search Settings", defaultBinding: "Mod+F", run: focusSettingsSearch },
];
