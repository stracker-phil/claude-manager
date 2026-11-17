import { useHistory } from "../navigation/history";
import { canGoBack, canGoForward, goBack, goForward } from "../navigation/travel";
import { openPalette } from "../state/store";
import type { PageCommand } from "./registry";

/** Go → Back, Forward and Go to Item…, File → Switch Project…; their keys are menu accelerators. */
export const NAVIGATION_COMMANDS: PageCommand[] = [
  { id: "history.back", title: "Back", when: () => canGoBack(useHistory.getState()), run: goBack },
  { id: "history.forward", title: "Forward", when: () => canGoForward(useHistory.getState()), run: goForward },
  { id: "palette.goTo", title: "Go to Item", run: () => openPalette("@") },
  { id: "palette.projects", title: "Switch Project", run: () => openPalette(":") },
];
