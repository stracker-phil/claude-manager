import { QueryCache, QueryClient } from "@tanstack/react-query";
import { toAppError } from "../api";
import { useStore } from "../state/store";

/** A query whose component shows its failure itself, so no toast says it again. */
export const QUIET = { quiet: true };

/** Data changes only when Rust says so (ADR 0014): no retries, never stale, no refetch on focus. A failed read shows
 *  as an error toast unless its query is `QUIET`. One per window; tests make a fresh one. */
export function createQueryClient(): QueryClient {
  return new QueryClient({
    queryCache: new QueryCache({
      onError: (error, query) => {
        if (!query.meta?.quiet) useStore.getState().toast("error", toAppError(error).message);
      },
    }),
    defaultOptions: {
      queries: { retry: false, staleTime: Infinity, refetchOnWindowFocus: false },
      mutations: { retry: false },
    },
  });
}
