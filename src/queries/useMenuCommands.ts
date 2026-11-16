import { useQuery } from "@tanstack/react-query";
import { api } from "../api";

export const MENU_COMMANDS_KEY = ["menuCommands"] as const;

/** The enabled menu items for the palette; asked again on every opening, since what is enabled changes. */
export function useMenuCommands() {
  return useQuery({ queryKey: MENU_COMMANDS_KEY, queryFn: api.menuCommands, refetchOnMount: "always" });
}
