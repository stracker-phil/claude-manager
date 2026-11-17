import { useShallow } from "zustand/react/shallow";
import { useListView } from "../queries/useListView";
import { listQuery } from "./rows";
import { useList } from "./state";

/** The list for the current mode, sidebar selection, search and filter, with the query and selection it is for. */
export function useCurrentList() {
  const restored = useList((s) => s.restored);
  const sidebar = useList((s) => s.sidebar);
  const query = useList(useShallow((s) => listQuery(s)));
  const view = useListView(query, restored).data;
  return { view, query, sidebar, restored };
}

/** The list for the current mode, sidebar selection, search and filter. */
export function useCurrentListView() {
  return useCurrentList().view;
}
