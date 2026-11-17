import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api, type ListQuery } from "../api";

/** Read again on `environment_changed` and `settings_changed`. */
export const LIST_VIEW_KEY = ["listView"] as const;

/** The sidebar's groups and the list's rows for a query; keeps showing the last answer while the next loads. */
export function useListView(query: ListQuery, enabled: boolean) {
  return useQuery({
    queryKey: [...LIST_VIEW_KEY, query],
    queryFn: () => api.listView(query),
    placeholderData: keepPreviousData,
    enabled,
  });
}
