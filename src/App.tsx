import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { type LaunchEvent } from "./api";
import { useMainCommands } from "./commands";
import { ConfirmHost, ErrorBoundary, setFocusFallback, Toasts, TooltipHost, useWindowErrors } from "@burrow/ui";
import { MenuHost } from "./components/menu";
import { ReviewHost } from "./editing/ReviewHost";
import { HistoryHost } from "./history/HistoryHost";
import { OperationsHost } from "./operations/OperationsHost";
import { RemovalHost } from "./operations/RemovalHost";
import { useEditorSync } from "./editing/useEditorSync";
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
import { focusList } from "./lib/focus";
import { logCrash, openLogFolder, reportError, toast } from "./lib/feedback";

const windowClient = createQueryClient();

setFocusFallback(focusList);

function MainRoot() {
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance);
  useEvents();
  useMainCommands();
  useUiStateSync();
  useNavigationSync();
  useEditorSync();
  useClaudeLaunched();
  useWindowErrors(reportError);
  const onLaunch = useCallback((event: LaunchEvent) => {
    if (event.type === "error") toast("error", event.message);
    if (event.type === "select") selectFromLaunch(event.target, event.mode, event.edit);
  }, []);
  useLaunchEvents(onLaunch);
  return (
    <>
      <ErrorBoundary onCrash={logCrash} onOpenLog={openLogFolder}>
        <Shell status={<StatusBar />} />
      </ErrorBoundary>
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
