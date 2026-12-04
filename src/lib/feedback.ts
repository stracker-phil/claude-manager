import { confirm as askBurrow, createRequestHelpers, toast as showToast, type Question, type ToastAction, type ToastKind } from "@burrow/ui";
import { api, toAppError } from "../api";

/** Shows a toast; an error also reaches the log. */
export function toast(kind: ToastKind, message: string, action?: ToastAction) {
  if (kind === "error") void api.logError(message).catch(() => {});
  showToast(kind, message, action);
}

/** `attempt(call, failure)` awaits a call and `fail(error, failure)` reports one: a failure shows as an error toast
 *  "<failure>: <reason>", which also reaches the log. `attempt` resolves to null when the call failed, `succeeded`
 *  (for a call without a value) to whether it went through. */
export const { attempt, fail, succeeded } = createRequestHelpers({
  messageOf: (error) => toAppError(error).message,
  report: (text) => toast("error", text),
});

/** Asks before something is lost. The sheet stays until it is answered: a press beside it doesn't cancel. */
export function confirm(question: Omit<Question, "dismissOnScrim">): Promise<boolean> {
  return askBurrow({ ...question, dismissOnScrim: false });
}

/** An uncaught error or rejected promise of the window: a toast, and the log. */
export function reportError(error: unknown) {
  toast("error", toAppError(error).message);
}

/** Opens the log folder in Finder, for the crash screen. */
export function openLogFolder() {
  void api.runCommand("app:logs").catch(() => {});
}

/** A part of the page that crashed, for the log. */
export function logCrash(report: string) {
  void api.logError(report).catch(() => {});
}
