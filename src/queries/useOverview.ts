import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { api } from "../api";

/** Read again on `environment_changed` and `settings_changed`; the preview's also on `preview_changed`. */
export const OVERVIEW_KEY = ["overview"] as const;
export const SESSION_PREVIEW_KEY = ["sessionPreview"] as const;
export const PREVIEW_SWITCHES_KEY = ["previewSwitches"] as const;

/** The environment overview and the sidebar's donut. */
export function useOverview() {
  return useQuery({ queryKey: OVERVIEW_KEY, queryFn: api.getOverview });
}

/** The session preview as its switches are (Rust holds them); keeps the last answer while the next loads. */
export function useSessionPreview(enabled = true) {
  return useQuery({
    queryKey: SESSION_PREVIEW_KEY,
    queryFn: api.sessionPreview,
    placeholderData: keepPreviousData,
    enabled,
  });
}

/** What the session preview leaves out and turns on. */
export function usePreviewSwitches() {
  return useQuery({ queryKey: PREVIEW_SWITCHES_KEY, queryFn: api.previewSwitches });
}
