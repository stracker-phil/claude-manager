import React from "react";
import { askedConfirmation, askedPrompt, installNativeMenuGuard, setUsageRecorder, shownMenu } from "@burrow/ui";
import ReactDOM from "react-dom/client";
import { api } from "./api";
import App from "./App";
import { applyInitialLook } from "./lib/theme";
import { registerCoreSettingsPages } from "./settings/pages";
import { useList } from "./list/state";
import { useStore } from "./state/store";
import "./styles";

// The palette lists the Settings pages.
registerCoreSettingsPages();
applyInitialLook();
installNativeMenuGuard();
setUsageRecorder(api.usageRecord);

// Lets scripts/dev/js.sh drive the debug build: the stores, and the open question, prompt or menu to answer or run.
// Release builds don't hand them to the page.
if (import.meta.env.VITE_DEV_HOOKS === "1") {
  window.claudeManager = useStore;
  window.claudeManagerList = useList;
  window.claudeManagerOverlays = { askedConfirmation, askedPrompt, shownMenu };
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
