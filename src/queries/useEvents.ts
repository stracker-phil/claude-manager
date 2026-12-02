import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { catchUpOnShow, invalidateEvent, type Invalidations } from "@burrow/ui/query";
import { api, type EventName } from "../api";
import { ENVIRONMENT_KEY, PROFILE_ENTRIES_KEY, PROFILES_KEY, RECENT_PROJECTS_KEY } from "./useEnvironment";
import { ITEM_DETAIL_KEY } from "./useItemDetail";
import { LAUNCH_UNAVAILABLE_KEY } from "./useLaunch";
import { LIST_VIEW_KEY } from "./useListView";
import { MENU_COMMANDS_KEY } from "./useMenuCommands";
import { MENU_SHORTCUTS_KEY } from "./useMenuShortcuts";
import { FILE_HISTORY_KEY, HISTORY_INFO_KEY } from "./useHistory";
import { GO_TO_ITEMS_KEY } from "./useNavigation";
import { OVERVIEW_KEY, PREVIEW_SWITCHES_KEY, SESSION_PREVIEW_KEY } from "./useOverview";
import { SESSION_DETAIL_KEY, SESSION_LIST_KEY } from "./useSessions";
import { SETTINGS_KEY } from "./useSettings";
import { SELECTION_SUMMARY_KEY, STATUS_HINTS_KEY } from "./useStatusBar";

/** Which reads each Rust event makes stale (ADR 0014). */
const INVALIDATES: Invalidations<EventName> = {
  settings_changed: [SETTINGS_KEY, MENU_SHORTCUTS_KEY, MENU_COMMANDS_KEY, ENVIRONMENT_KEY, PROFILES_KEY, PROFILE_ENTRIES_KEY, LIST_VIEW_KEY, ITEM_DETAIL_KEY, OVERVIEW_KEY, SESSION_PREVIEW_KEY, SESSION_DETAIL_KEY, SELECTION_SUMMARY_KEY, STATUS_HINTS_KEY],
  environment_changed: [ENVIRONMENT_KEY, PROFILES_KEY, PROFILE_ENTRIES_KEY, RECENT_PROJECTS_KEY, LIST_VIEW_KEY, ITEM_DETAIL_KEY, OVERVIEW_KEY, SESSION_PREVIEW_KEY, PREVIEW_SWITCHES_KEY, SESSION_LIST_KEY, SESSION_DETAIL_KEY, GO_TO_ITEMS_KEY, LAUNCH_UNAVAILABLE_KEY, SELECTION_SUMMARY_KEY],
  preview_changed: [SESSION_PREVIEW_KEY, PREVIEW_SWITCHES_KEY, MENU_COMMANDS_KEY],
  history_changed: [FILE_HISTORY_KEY, HISTORY_INFO_KEY],
};

const EVENTS = Object.keys(INVALIDATES) as EventName[];

/** Refetches the queries a Rust event makes stale, and on showing again what went stale while hidden; every window
 *  mounts it once. */
export function useEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const stops = EVENTS.map((event) => api.on(event, () => invalidateEvent(client, INVALIDATES, event)));
    const stopCatchingUp = catchUpOnShow(client);
    return () => {
      stopCatchingUp();
      stops.forEach((stop) => void stop.then((unlisten) => unlisten()));
    };
  }, [client]);
}
