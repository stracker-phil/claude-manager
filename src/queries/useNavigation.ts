import { useQuery } from "@tanstack/react-query";
import { useCallback } from "react";
import { api } from "../api";

export const GO_TO_ITEMS_KEY = ["goToItems"] as const;
export const GLOSSARY_KEY = ["glossary"] as const;

/** Go To's items, the ones opened last first; asked again on every opening, since opening an item reorders them,
 *  and on `environment_changed`. */
export function useGoToItems() {
  return useQuery({ queryKey: GO_TO_ITEMS_KEY, queryFn: api.goToItems, refetchOnMount: "always" });
}

/** The explanation of a glossary term (`every-session`, `source:user`, `property:paths`), for a label's tooltip;
 *  undefined while the glossary loads or for a term it doesn't have. */
export function useGlossary(): (key: string) => string | undefined {
  const { data } = useQuery({ queryKey: GLOSSARY_KEY, queryFn: api.glossary });
  return useCallback((key: string) => data?.find((entry) => entry.key === key)?.text, [data]);
}
