import { api, toAppError, type ReviewLayout } from "../api";
import { closeWindow } from "../commands/closeWindow";
import { useStore } from "../state/store";
import { isDirty, useEditor } from "./state";

const toast = (kind: "error" | "success", message: string) => useStore.getState().toast(kind, message);

/** Edit (⌘E): opens the editor on the row `id`; a row that can't be edited says why. Unsaved changes stay: opening
 *  would replace them, also when the request comes from outside (`claude-manager item --edit`). */
export async function startEditing(id: string) {
  if (isDirty(useEditor.getState())) return;
  try {
    useEditor.getState().open(await api.itemDraft(id));
  } catch (e) {
    toast("error", `Can't edit this: ${toAppError(e).message}`);
  }
}

/** True when there is nothing to lose, or the owner chose to discard the changes. */
export async function confirmDiscard(): Promise<boolean> {
  const state = useEditor.getState();
  if (!isDirty(state)) return true;
  return useStore.getState().confirm({
    title: "Discard your changes?",
    text: `Your changes to ${state.form?.title ?? "this file"} are lost; the file stays as it is.`,
    action: "Discard",
  });
}

/** Cancel: leaves the editor, asking first when there are changes. */
export async function cancelEditing() {
  if (await confirmDiscard()) useEditor.getState().close();
}

/** Before the window shows something else (another environment): closes the editor, asking first when there are
 *  changes; false keeps it open. */
export async function leaveEditing(): Promise<boolean> {
  if (!useEditor.getState().form) return true;
  if (!(await confirmDiscard())) return false;
  useEditor.getState().close();
  return true;
}

/** Save (⌘S) and Show Changes (⇧⌘D): Rust plans the draft and the review sheet shows the plan. */
export async function reviewDraft() {
  const { form, draft, busy } = useEditor.getState();
  if (!form || !draft || busy) return;
  useEditor.getState().setBusy(true);
  try {
    useEditor.getState().showReview(await api.planItemEdit(form.id, draft, form.base));
  } catch (e) {
    const error = toAppError(e);
    if (error.field) useEditor.getState().setSaveError({ field: error.field.path, message: error.field.message });
    toast("error", error.field ? `Can't save: ${error.field.message}` : error.message);
  } finally {
    useEditor.getState().setBusy(false);
  }
}

/** Back to Editor (Esc): closes the review and drops its plan. */
export function backToEditor() {
  const { review } = useEditor.getState();
  useEditor.getState().showReview(null);
  if (review) void api.discardPlan(review.id).catch(() => {});
}

/** Apply (⌘↩): writes the reviewed plan, then keeps editing the saved file. */
export async function applyReview() {
  const { review, form, busy } = useEditor.getState();
  if (!review || !form || busy || !review.changed) return;
  useEditor.getState().setBusy(true);
  try {
    await api.applyPlan(review.id);
  } catch (e) {
    useEditor.getState().showReview(null);
    useEditor.getState().setBusy(false);
    toast("error", toAppError(e).message);
    return;
  }
  useEditor.getState().showReview(null);
  toast("success", `Saved ${review.files[0]?.displayPath ?? form.title}`);
  try {
    useEditor.getState().open(await api.itemDraft(form.id));
  } catch {
    useEditor.getState().close();
  }
  useEditor.getState().setBusy(false);
}

/** Inline or side by side, remembered in `ui.json`. */
export function setReviewLayout(layout: ReviewLayout) {
  useEditor.setState({ layout });
  void api.setReviewLayout(layout).catch(() => {});
}

/** Rust asks before the window closes with unsaved changes: discard them and close, or stay. */
export async function confirmClose() {
  if (!(await leaveEditing())) return;
  await api.setUnsavedChanges(false).catch(() => {});
  closeWindow();
}

/** Rust asks before Open Recent, Close Project or a profile switch with unsaved changes: discard them and switch,
 *  or stay. */
export async function confirmSwitch() {
  if (!(await leaveEditing())) return;
  await api.setUnsavedChanges(false).catch(() => {});
  void api.runCommand("environment:continueSwitch").catch((e: unknown) => toast("error", toAppError(e).message));
}

/** Rust asks before Open Project… with unsaved changes: discard them and choose a project, or stay. */
export async function confirmOpenProject() {
  if (!(await leaveEditing())) return;
  await api.setUnsavedChanges(false).catch(() => {});
  void api.runCommand("project:open").catch((e: unknown) => toast("error", toAppError(e).message));
}
