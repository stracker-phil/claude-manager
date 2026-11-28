import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api } from "../api";
import { QUIET } from "./queryClient";

/** Read again on `environment_changed` and `settings_changed`. */
export const ITEM_DETAIL_KEY = ["itemDetail"] as const;

/** The detail of a list row; keeps showing the last one while the next loads, so the pane never blanks. */
export function useItemDetail(id: string | null) {
  return useQuery({
    queryKey: [...ITEM_DETAIL_KEY, id],
    meta: QUIET,
    queryFn: () => api.itemDetail(id!),
    placeholderData: keepPreviousData,
    enabled: id !== null,
  });
}
