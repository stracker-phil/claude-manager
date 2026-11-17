import { useShallow } from "zustand/react/shallow";
import { useListView } from "../queries/useListView";
import { listQuery } from "./rows";
import { useList } from "./state";

/** The list for the current mode, sidebar selection, search and filter. */
export function useCurrentListView() {
  const restored = useList((s) => s.restored);
  const query = useList(useShallow((s) => listQuery(s)));
  return useListView(query, restored).data;
}
