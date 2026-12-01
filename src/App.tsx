import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { type LaunchEvent } from "./api";
import { useMainCommands } from "./commands";
import { ConfirmHost } from "./components/ConfirmSheet";
import { MenuHost } from "./components/menu";
import { Toasts } from "./components/Toasts";
import { ReviewHost } from "./editing/ReviewHost";
import { HistoryHost } from "./history/HistoryHost";
import { OperationsHost } from "./operations/OperationsHost";
import { RemovalHost } from "./operations/RemovalHost";
import { useEditorSync } from "./editing/useEditorSync";
import { TooltipHost } from "./components/TooltipHost";
import { useAppearance } from "./lib/theme";
import { useLaunchEvents } from "./lib/useLaunchEvents";
import { useUiStateSync } from "./list/useUiStateSync";
import { selectFromLaunch } from "./navigation/travel";
import { useNavigationSync } from "./navigation/useNavigationSync";
import { CommandPalette } from "./palette/CommandPalette";
import { createQueryClient } from "./queries/queryClient";
import { useEvents } from "./queries/useEvents";
import { useSettings } from "./queries/useSettings";
import { StatusBar } from "./shell/StatusBar";
import { Shell } from "./shell/Shell";
import { useClaudeLaunched } from "./shell/useClaudeLaunched";
import { useStore } from "./state/store";

const windowClient = createQueryClient();

function MainRoot() {
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance);
  useEvents();
  useMainCommands();
  useUiStateSync();
  useNavigationSync();
  useEditorSync();
  useClaudeLaunched();
  const toast = useStore((s) => s.toast);
  const onLaunch = useCallback(
    (event: LaunchEvent) => {
      if (event.type === "error") toast("error", event.message);
      if (event.type === "select") selectFromLaunch(event.target, event.mode, event.edit);
    },
    [toast],
  );
  useLaunchEvents(onLaunch);
  return (
    <>
      <Shell status={<StatusBar />} />
      <CommandPalette />
      <MenuHost />
      <ReviewHost />
      <OperationsHost />
      <RemovalHost />
      <HistoryHost />
      <Toasts />
      <ConfirmHost />
      <TooltipHost />
    </>
  );
}

/** Tests pass a fresh client. */
export default function App({ client = windowClient }: { client?: QueryClient }) {
  return (
    <QueryClientProvider client={client}>
      <MainRoot />
    </QueryClientProvider>
  );
}
