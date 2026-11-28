import { useQuery } from "@tanstack/react-query";
import { api } from "../api";
import { QUIET } from "./queryClient";

/** Read again on `history_changed`. */
export const FILE_HISTORY_KEY = ["fileHistory"] as const;
export const HISTORY_INFO_KEY = ["historyInfo"] as const;

/** The applied changes that touched the file at `path`, newest first. */
export function useFileHistory(path: string) {
  return useQuery({ queryKey: [...FILE_HISTORY_KEY, path], queryFn: () => api.fileHistory(path), meta: QUIET });
}

/** How many changes the history keeps, and its limits. */
export function useHistoryInfo() {
  return useQuery({ queryKey: HISTORY_INFO_KEY, queryFn: api.historyInfo });
}
