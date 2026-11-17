import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import { useDebounced } from "../lib/useDebounced";
import { useListView } from "../queries/useListView";
import { listQuery } from "./rows";
import { useList } from "./state";

/** How long the search waits for the next keystroke before it asks Rust. */
const SEARCH_DELAY_MS = 120;

/** The list for the current mode, sidebar selection, search and filter, with the query and selection it is for. The
 *  search asks once typing pauses; clearing it asks at once. */
export function useCurrentList() {
  const restored = useList((s) => s.restored);
  const sidebar = useList((s) => s.sidebar);
  const typed = useList(useShallow((s) => listQuery(s)));
  const settled = useDebounced(typed.search, SEARCH_DELAY_MS);
  const search = typed.search === "" ? "" : settled;
  const query = useMemo(() => ({ ...typed, search }), [typed, search]);
  const view = useListView(query, restored).data;
  return { view, query, sidebar, restored };
}

/** The list for the current mode, sidebar selection, search and filter. */
export function useCurrentListView() {
  return useCurrentList().view;
}
