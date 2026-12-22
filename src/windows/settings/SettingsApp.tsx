import { useCallback, useEffect, useState } from "react";
import { ConfirmHost, ErrorBoundary, resolveSettingsTarget, SettingsWindow, Toasts, TooltipHost, trackWindowFocus, useRecordedOverlays, useRecordedView, useWindowErrors, type SettingsReveal } from "@burrow/ui";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import { useSettingsCommands } from "../../commands";
import { useAppearance } from "../../lib/theme";
import { logCrash, openLogFolder, reportUncaught } from "../../lib/feedback";
import { createQueryClient } from "../../queries/queryClient";
import { useEvents } from "../../queries/useEvents";
import { useSettings } from "../../queries/useSettings";
import { settingsPages, useSettingsPages } from "../../registry/settingsPages";

const windowClient = createQueryClient();

/** Where an id Rust names (a page or a row) leads: the page, and the row to reveal there. */
function placeOf(id: string | undefined): { page: string; reveal?: SettingsReveal } {
  const target = resolveSettingsTarget(settingsPages(), id);
  return { page: target?.page ?? "", reveal: target?.row ? { row: target.row } : undefined };
}

/** The page or row Rust opened the window at (`?page=`). */
const initialPlace = () => placeOf(new URLSearchParams(window.location.search).get("page") ?? undefined);

function SettingsRoot() {
  const pages = useSettingsPages();
  const [place, setPlace] = useState(initialPlace);
  const open = useCallback((id: string) => setPlace(placeOf(id)), []);
  const turnTo = useCallback((page: string) => setPlace({ page }), []);
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance);
  useEvents();
  useSettingsCommands();
  useEffect(trackWindowFocus, []);
  useWindowErrors(reportUncaught);
  useRecordedOverlays();
  const shown = place.page || pages[0]?.id;
  useRecordedView(shown ? `settings/${shown}` : null);
  useEffect(() => {
    const stopListening = api.on("open_settings", open);
    return () => void stopListening.then((stop) => stop());
  }, [open]);
  return (
    <>
      <ErrorBoundary onCrash={logCrash} onOpenLog={openLogFolder}>
        <SettingsWindow pages={pages} page={place.page} reveal={place.reveal} onPageChange={turnTo} />
      </ErrorBoundary>
      <Toasts />
      <ConfirmHost />
      <TooltipHost />
    </>
  );
}

/** Tests pass a fresh client; pages must be registered before this renders. */
export function SettingsApp({ client = windowClient }: { client?: QueryClient }) {
  return (
    <QueryClientProvider client={client}>
      <SettingsRoot />
    </QueryClientProvider>
  );
}
