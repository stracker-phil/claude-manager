import { useQuery } from "@tanstack/react-query";
import { api } from "../api";
import { QUIET } from "./queryClient";

export const ENVIRONMENT_KEY = ["environment"] as const;
export const PROFILES_KEY = ["profiles"] as const;
export const RECENT_PROJECTS_KEY = ["recentProjects"] as const;
export const PROFILE_ENTRIES_KEY = ["profileEntries"] as const;

/** The open environment with every item, its cost and the totals; read again on `environment_changed` and on
 *  `settings_changed` (the core share). */
export function useEnvironment() {
  return useQuery({ queryKey: ENVIRONMENT_KEY, queryFn: api.getEnvironment });
}

/** Every profile for the profile pop-up; read again on `environment_changed` and `settings_changed` (added folders). */
export function useProfiles() {
  return useQuery({ queryKey: PROFILES_KEY, queryFn: api.listProfiles });
}

/** The recent projects for the project pop-up; read again on `environment_changed`. */
export function useRecentProjects() {
  return useQuery({ queryKey: RECENT_PROJECTS_KEY, queryFn: api.recentProjects });
}

/** Every profile for Settings → Profiles, with where it was found; read again on both events. */
export function useProfileEntries() {
  return useQuery({ queryKey: PROFILE_ENTRIES_KEY, queryFn: api.profileEntries, meta: QUIET });
}
