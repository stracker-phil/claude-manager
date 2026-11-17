import { useQuery } from "@tanstack/react-query";
import { api } from "../api";

export const LAUNCH_UNAVAILABLE_KEY = ["launchUnavailable"] as const;
const TERMINALS_KEY = ["terminals"] as const;

/** Why Launch Claude Code is off, or `null`; asked again when the environment changes (a reload included). */
export function useLaunchUnavailable() {
  return useQuery({ queryKey: LAUNCH_UNAVAILABLE_KEY, queryFn: api.launchUnavailable });
}

/** The terminal apps for Settings → Claude Code; asked again on every opening, since apps come and go. */
export function useTerminals() {
  return useQuery({ queryKey: TERMINALS_KEY, queryFn: api.listTerminals, refetchOnMount: "always" });
}
