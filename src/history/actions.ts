import { api, toAppError, type HistoryEntry, type ListRow } from "../api";
import { selectedRow } from "../detail/actions";
import { useStore } from "../state/store";
import { useHistory } from "./state";

const toast = (kind: "error" | "success", message: string) => useStore.getState().toast(kind, message);

/** A row whose file has a history: one with a path that isn't a folder. */
export const hasHistory = (row: ListRow | null | undefined): row is ListRow & { path: string } => !!row?.path && row.kind !== "folder";

/** Show History… : the list of the applied changes that touched the row's file. */
export function openHistory(row = selectedRow()) {
  if (!hasHistory(row)) return;
  useHistory.getState().open({ path: row.path, name: row.name });
}

export function closeHistory() {
  useHistory.getState().close();
}

/** Runs `task` with the sheet busy; a failure shows as an error toast starting with `errorPrefix`. */
async function runBusy(errorPrefix: string, task: () => Promise<void>) {
  if (useHistory.getState().busy) return;
  useHistory.getState().setBusy(true);
  try {
    await task();
  } catch (e) {
    toast("error", `${errorPrefix}: ${toAppError(e).message}`);
  } finally {
    useHistory.getState().setBusy(false);
  }
}

/** Show Changes: what the file held before `entry`, compared with what it holds now. */
export async function showChanges(entry: HistoryEntry) {
  const { file } = useHistory.getState();
  if (!file) return;
  await runBusy("Can't show the changes", async () => {
    useHistory.getState().showChanges(entry, await api.historyChanges(entry.id, file.path));
  });
}

/** Revert…: Rust plans undoing `entry` and the review shows it; a file changed since refuses it. */
export async function reviewRevert(entry: HistoryEntry) {
  await runBusy("Can't revert this", async () => {
    useHistory.getState().showReview(await api.planRevert(entry.id));
  });
}

/** Back (Esc in the review or Show Changes); a revert's plan is dropped. */
export function backInHistory() {
  const { review } = useHistory.getState();
  useHistory.getState().back();
  if (review) void api.discardPlan(review.id).catch(() => {});
}

/** Apply (⌘↩) in the review: writes the revert, which the history records in turn. When it fails, the list shows
 *  again so the owner can retry or go back. */
export async function applyRevert() {
  const { review, busy } = useHistory.getState();
  if (!review || busy || !review.changed) return;
  useHistory.getState().setBusy(true);
  try {
    await api.applyPlan(review.id);
  } catch (e) {
    toast("error", toAppError(e).message);
    useHistory.getState().setBusy(false);
    useHistory.getState().toList();
    void api.discardPlan(review.id).catch(() => {});
    return;
  }
  toast("success", review.summary);
  useHistory.getState().close();
}
