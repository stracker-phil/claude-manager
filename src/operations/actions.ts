import { api, toAppError, type Landing, type Operation, type OperationCheck, type PlanView } from "../api";
import { selectedRow } from "../detail/actions";
import { leaveEditing } from "../editing/actions";
import { useList } from "../list/state";
import { goToItem } from "../navigation/travel";
import { useStore, type ToastAction } from "../state/store";
import { useOperations, type OperationSheet } from "./state";

const toast = (kind: "error" | "success", message: string, action?: ToastAction) => useStore.getState().toast(kind, message, action);

/** New Item (⌘N): the sheet, preselected from the selected row and the sidebar group. */
export async function openNewItem() {
  const { sidebar } = useList.getState();
  try {
    const form = await api.newItemForm({ row: selectedRow()?.id ?? null, group: sidebar.kind === "group" ? sidebar.key : null });
    const request = { type: form.type, place: form.place, name: "", description: "", paths: [] };
    useOperations.getState().open({ kind: "newItem", form, request }, form.check);
  } catch (e) {
    toast("error", `Can't make a new item: ${toAppError(e).message}`);
  }
}

/** New File (⌥⌘N): the sheet for the folder of `row` (a folder row, or the selected file's folder). */
export async function openNewFile(row = selectedRow()?.id) {
  if (!row) return;
  try {
    const form = await api.newFileForm(row);
    useOperations.getState().open({ kind: "newFile", form, request: { row, name: "" } }, form.check);
  } catch (e) {
    toast("error", `Can't make a file there: ${toAppError(e).message}`);
  }
}

const FAILURE: Record<Operation, string> = {
  duplicate: "Can't duplicate this",
  move: "Can't move this",
  rename: "Can't rename this",
  convert: "Can't convert this",
};

/** Duplicate (⌘D), Move…, Rename… and Convert to Skill on the row `id`; a row Rust refuses says why. */
export async function openTransfer(operation: Operation, id = selectedRow()?.id) {
  if (!id) return;
  try {
    const form = await api.transferForm(operation, id);
    const request = { operation, id, place: form.place, name: form.name };
    useOperations.getState().open({ kind: "transfer", form, request }, form.check, ["name"]);
  } catch (e) {
    toast("error", `${FAILURE[operation]}: ${toAppError(e).message}`);
  }
}

/** Rust's check of what the sheet holds now. */
export function checkSheet(sheet: OperationSheet): Promise<OperationCheck> {
  switch (sheet.kind) {
    case "newItem":
      return api.checkNewItem(sheet.request);
    case "newFile":
      return api.checkNewFile(sheet.request);
    case "transfer":
      return api.checkTransfer(sheet.request);
  }
}

function planSheet(sheet: OperationSheet): Promise<PlanView> {
  switch (sheet.kind) {
    case "newItem":
      return api.planNewItem(sheet.request);
    case "newFile":
      return api.planNewFile(sheet.request);
    case "transfer":
      return api.planTransfer(sheet.request);
  }
}

/** The sheet's primary button: Rust plans the operation and the review shows it. */
export async function reviewSheet() {
  const { sheet, busy, checked } = useOperations.getState();
  if (!sheet || busy) return;
  useOperations.getState().setBusy(true);
  try {
    if (checked !== sheet.request) {
      const check = await checkSheet(sheet);
      useOperations.getState().setCheck(check, sheet.request);
      if (check.errors.length > 0) return;
    }
    useOperations.getState().showReview(await planSheet(sheet));
  } catch (e) {
    toast("error", toAppError(e).message);
  } finally {
    useOperations.getState().setBusy(false);
  }
}

/** Back (Esc in the review): the sheet again, as it was filled in; the plan is dropped. */
export function backToSheet() {
  const { review } = useOperations.getState();
  useOperations.getState().showReview(null);
  if (review) void api.discardPlan(review.id).catch(() => {});
}

/** Cancel (Esc in the sheet). */
export function closeSheet() {
  useOperations.getState().close();
}

/** Apply (⌘↩): writes the reviewed plan, then selects what it made, or offers Show when it went elsewhere. */
export async function applyOperation() {
  const { review, busy } = useOperations.getState();
  if (!review || busy || !review.changed) return;
  useOperations.getState().setBusy(true);
  let landing: Landing;
  try {
    landing = await api.applyOperation(review.id);
  } catch (e) {
    useOperations.getState().close();
    toast("error", toAppError(e).message);
    return;
  }
  useOperations.getState().close();
  if (landing.inCurrent) {
    toast("success", landing.message);
    await selectLanding(landing.path);
  } else {
    toast("success", landing.message, { label: "Show", run: () => void showLanding(landing) });
  }
}

/** Selects the row of the file at `path` in the open environment, where Rust says it shows. */
export async function selectLanding(path: string) {
  try {
    const row = await api.landingRow(path);
    if (row.kind === "item") {
      goToItem(row.item);
      return;
    }
    useList.setState({ mode: row.mode, sidebar: row.sidebar, selected: row.selected, selectedRow: null, search: "" });
  } catch (e) {
    toast("error", `Can't show it: ${toAppError(e).message}`);
  }
}

/** Show: opens the environment that lists what the operation made, then selects it. */
export async function showLanding(landing: Landing) {
  if (!(await leaveEditing())) return;
  try {
    await api.selectEnvironment(landing.profile, landing.project);
  } catch (e) {
    toast("error", `Can't open ${landing.label}: ${toAppError(e).message}`);
    return;
  }
  await selectLanding(landing.path);
}
