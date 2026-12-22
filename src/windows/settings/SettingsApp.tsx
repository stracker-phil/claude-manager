import { SettingsWindow, useSettingsRoute, WindowRoot } from "@burrow/ui";
import { QueryClientProvider, type QueryClient } from "@tanstack/react-query";
import { api } from "../../api";
import { useSettingsCommands } from "../../commands";
import { useAppearance } from "../../lib/theme";
import { logCrash, openLogFolder, reportUncaught } from "../../lib/feedback";
import { createQueryClient } from "../../queries/queryClient";
import { useEvents } from "../../queries/useEvents";
import { useSettings } from "../../queries/useSettings";
import { useSettingsPages } from "../../registry/settingsPages";

const windowClient = createQueryClient();

/** Rust names the page or row the open window should show. */
const listen = (open: (id: string) => void) => api.on("open_settings", open);

function SettingsRoot() {
  const pages = useSettingsPages();
  const { page, onPageChange, reveal } = useSettingsRoute(pages, { listen });
  const { data: settings } = useSettings();
  useAppearance(settings?.appearance);
  useEvents();
  useSettingsCommands();
  return (
    <WindowRoot onError={reportUncaught} onCrash={logCrash} onOpenLog={openLogFolder}>
      <SettingsWindow pages={pages} page={page} reveal={reveal} onPageChange={onPageChange} />
    </WindowRoot>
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
