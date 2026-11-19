import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api, type ExportRequest } from "../api";

/** Read again on `environment_changed`; Claude Code writes the logs, so every visit reads them afresh too. */
export const SESSION_LIST_KEY = ["sessionList"] as const;
export const SESSION_DETAIL_KEY = ["sessionDetail"] as const;
export const SESSION_EXPORT_KEY = ["sessionExport"] as const;

/** The open project's past sessions. */
export function useSessionList(enabled = true) {
  return useQuery({ queryKey: SESSION_LIST_KEY, queryFn: api.sessionList, enabled, staleTime: 0 });
}

/** The past session `id`; none while the preview is selected. */
export function useSessionDetail(id: string | null) {
  return useQuery({
    queryKey: [...SESSION_DETAIL_KEY, id],
    queryFn: () => api.sessionDetail(id ?? ""),
    enabled: id !== null,
    placeholderData: keepPreviousData,
  });
}

/** What exporting a past session as `request` asks would save; the last preview stays while the next one loads. */
export function useSessionExport(request: ExportRequest) {
  return useQuery({
    queryKey: [...SESSION_EXPORT_KEY, request],
    queryFn: () => api.sessionExportPreview(request),
    placeholderData: keepPreviousData,
  });
}
