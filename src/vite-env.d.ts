/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "1" in the debug app bundle (`bun run build:app`), which the dev scripts drive. */
  readonly VITE_DEV_HOOKS?: string;
}

interface Window {
  claudeManager?: typeof import("./state/store").useStore;
  claudeManagerList?: typeof import("./list/state").useList;
  claudeManagerOverlays?: {
    askedConfirmation: typeof import("@burrow/ui").askedConfirmation;
    askedPrompt: typeof import("@burrow/ui").askedPrompt;
    shownMenu: typeof import("@burrow/ui").shownMenu;
  };
}
