import { api, toAppError } from "../api";
import { toast } from "../lib/feedback";

/** Hides the window in front; the app keeps running (ADR 0035). */
export function closeWindow() {
  api.runCommand("window:close").catch((e: unknown) => toast("error", `Could not close the window: ${toAppError(e).message}`));
}
