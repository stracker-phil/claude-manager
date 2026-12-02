import { createQueryClient as createBurrowQueryClient, type ReadMeta } from "@burrow/ui/query";
import type { QueryClient } from "@tanstack/react-query";
import { toAppError } from "../api";
import { toast } from "../lib/feedback";

/** A query whose component shows its failure itself, so no toast says it again. */
export const QUIET: ReadMeta = { quiet: true };

/** Burrow's client (ADR 0014: data changes only when Rust says so); a failed read shows as an error toast unless its
 *  query is `QUIET`. One per window; tests make a fresh one. */
export function createQueryClient(): QueryClient {
  return createBurrowQueryClient({ onError: (error) => toast("error", toAppError(error).message) });
}
