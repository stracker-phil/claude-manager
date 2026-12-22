import { settingsWindowCommands } from "@burrow/ui";
import { closeWindow } from "./closeWindow";

/** The Settings window's own keys; ⌘W is the File menu's Close Window. */
export const SETTINGS_COMMANDS = settingsWindowCommands({ close: closeWindow });
