import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { api, toAppError, type LaunchEvent } from "./api";
import { useMainCommands } from "./commands";
import {
  ConfirmHost,
  ErrorBoundary,
  MenuHost,
  setFocusFallback,
  Toasts,
  TooltipHost,
  useLaunchEvents,
  useRecordedOverlays,
  useRecordedView,
  useWindowErrors,
  type LaunchEventsOptions,
  type LaunchStage,
} from "@burrow/ui";
import { ReviewHost } from "./editing/ReviewHost";
import { HistoryHost } from "./history/HistoryHost";
import { OperationsHost } from "./operations/OperationsHost";
import { RemovalHost } from "./operations/RemovalHost";
import { useEditorSync } from "./editing/useEditorSync";
import { useAppearance } from "./lib/theme";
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
import { useList } from "./list/state";
import { mainRoute } from "./usage/usageId";
import { logCrash, openLogFolder, reportError, toast } from "./lib/feedback";

const windowClient = createQueryClient();

setFocusFallback(focusList);

/** What the main window was doing when a launch event failed, for the log. */
const LAUNCH_STAGE_TEXT: Record<LaunchStage, string> = { listen: "listening", ready: "asking for held events", handle: "handling it" };

/** What a launch, a second launch or the command line asks of the main window. */
const LAUNCH_EVENTS: LaunchEventsOptions<LaunchEvent> = {
  listen: (handler) => api.on("launch", handler),
  ready: () => api.launchListen(),
  handle: (event) => {
    if (event.type === "error") toast("error", event.message);
    if (event.type === "select") selectFromLaunch(event.target, event.mode, event.edit);
  },
  onError: (e, stage) => void api.logError(`A launch event failed while ${LAUNCH_STAGE_TEXT[stage]}: ${toAppError(e).message}`).catch(() => {}),
};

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
  useLaunchEvents(LAUNCH_EVENTS);
  useRecordedOverlays();
  useRecordedView(useList((s) => mainRoute(s.mode, s.sidebar.kind)));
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
