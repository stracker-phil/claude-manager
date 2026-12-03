import { api } from "../api";
import { fail } from "../lib/feedback";

/** Hides the window in front; the app keeps running (ADR 0035). */
export function closeWindow() {
  api.runCommand("window:close").catch((e: unknown) => fail(e, "Could not close the window"));
}
