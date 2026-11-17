import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api } from "../api";

/** Read again on `environment_changed` and `settings_changed`. */
export const OVERVIEW_KEY = ["overview"] as const;
export const SESSION_PREVIEW_KEY = ["sessionPreview"] as const;

/** The environment overview and the sidebar's donut. */
export function useOverview() {
  return useQuery({ queryKey: OVERVIEW_KEY, queryFn: api.getOverview });
}

/** The session preview with the sources keyed in `off` switched off; keeps the last answer while the next loads. */
export function useSessionPreview(off: string[], enabled = true) {
  return useQuery({
    queryKey: [...SESSION_PREVIEW_KEY, off],
    queryFn: () => api.sessionPreview(off),
    placeholderData: keepPreviousData,
    enabled,
  });
}
