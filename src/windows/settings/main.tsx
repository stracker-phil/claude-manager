import React from "react";
import { askedConfirmation, askedPrompt, installNativeMenuGuard, setUsageRecorder, shownMenu } from "@burrow/ui";
import ReactDOM from "react-dom/client";
import { api } from "../../api";
import { applyInitialLook } from "../../lib/theme";
import { registerCoreSettingsPages } from "../../settings/pages";
import { useStore } from "../../state/store";
import "../../styles";
import { SettingsApp } from "./SettingsApp";

registerCoreSettingsPages();
applyInitialLook();
installNativeMenuGuard();
setUsageRecorder(api.usageRecord);

// The dev scripts drive the debug build through the store and the open question, prompt or menu.
if (import.meta.env.VITE_DEV_HOOKS === "1") {
  window.claudeManager = useStore;
  window.claudeManagerOverlays = { askedConfirmation, askedPrompt, shownMenu };
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <SettingsApp />
  </React.StrictMode>,
);
