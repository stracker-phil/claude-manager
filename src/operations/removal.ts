import { create } from "zustand";
import { api, toAppError, type PlanView } from "../api";
import { selectedRow } from "../detail/actions";
import { useList } from "../list/state";
import { useStore } from "../state/store";

/** Remove…: the reviewed plan Rust made; UI only. */
interface RemovalState {
  review: PlanView | null;
  busy: boolean;
  /** The sidebar group that goes with the removal (an uninstalled plugin's); All Items replaces it. */
  emptiedGroup: string | null;
}

export const useRemoval = create<RemovalState>()(() => ({ review: null, busy: false, emptiedGroup: null }));

const toast = (kind: "error" | "success", message: string) => useStore.getState().toast(kind, message);

/** Whether Rust offers Remove… on the row: an item, or its file's row, from a source the owner writes. */
export const removable = (row = selectedRow()) => !!row?.removable;

/** Remove… on the row `id`: the review of what goes; a row Rust refuses says why. */
export async function openRemoval(id = selectedRow()?.id) {
  if (id) await openReview(() => api.planRemoval(id), null);
}

/** Uninstall Plugin… is offered: the row's item comes from a plugin. */
export const uninstallable = (row = selectedRow()) => !!row?.plugin;

/** Uninstall Plugin… for `pluginId`; `group` defaults to the sidebar group shown while listing sources. */
export async function openPluginRemoval(pluginId = selectedRow()?.plugin, group?: string) {
  if (!pluginId) return;
  const { mode, sidebar } = useList.getState();
  const shown = mode === "sources" && sidebar.kind === "group" ? sidebar.key : null;
  await openReview(() => api.planPluginRemoval(pluginId), group ?? shown);
}

async function openReview(plan: () => Promise<PlanView>, emptiedGroup: string | null) {
  if (useRemoval.getState().busy) return;
  useRemoval.setState({ busy: true });
  try {
    useRemoval.setState({ review: await plan(), busy: false, emptiedGroup });
  } catch (e) {
    useRemoval.setState({ busy: false });
    toast("error", `Can't remove this: ${toAppError(e).message}`);
  }
}

/** Cancel (Esc): the plan is dropped. */
export function cancelRemoval() {
  const { review } = useRemoval.getState();
  useRemoval.setState({ review: null, busy: false, emptiedGroup: null });
  if (review) void api.discardPlan(review.id).catch(() => {});
}

/** Remove (⌘↩): applies the plan; the removed row's selection is let go. */
export async function applyRemoval() {
  const { review, busy, emptiedGroup } = useRemoval.getState();
  if (!review || busy || !review.changed) return;
  useRemoval.setState({ busy: true });
  try {
    const message = await api.applyRemoval(review.id);
    const list = useList.getState();
    list.select(null);
    const showsEmptiedGroup = list.sidebar.kind === "group" && list.sidebar.key === emptiedGroup;
    if (showsEmptiedGroup) list.selectSidebar({ kind: "all" });
    toast("success", message);
  } catch (e) {
    toast("error", toAppError(e).message);
  } finally {
    useRemoval.setState({ review: null, busy: false, emptiedGroup: null });
  }
}
