import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api, type ListQuery, type SidebarSelection } from "../api";

/** Read again on `environment_changed` and `settings_changed` (the core share). */
export const SELECTION_SUMMARY_KEY = ["selectionSummary"] as const;
/** Read again on `settings_changed` (a changed key). */
export const STATUS_HINTS_KEY = ["statusHints"] as const;

/** The status bar's line about the shown row, else the sidebar's page or group; keeps the last line while the
 *  next loads, so the bar never blanks. */
export function useSelectionSummary(query: ListQuery, sidebar: SidebarSelection, row: string | null, enabled: boolean) {
  return useQuery({
    queryKey: [...SELECTION_SUMMARY_KEY, query, sidebar, row],
    queryFn: () => api.selectionSummary(query, sidebar, row),
    placeholderData: keepPreviousData,
    enabled,
  });
}

/** The status bar's key hints with their current keys. */
export function useStatusHints() {
  return useQuery({ queryKey: STATUS_HINTS_KEY, queryFn: api.statusHints });
}
