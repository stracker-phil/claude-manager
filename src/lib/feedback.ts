import { createErrorReporting } from "@burrow/ui";
import { api, toAppError } from "../api";

/** Failures shown as error toasts; the log gets their label and kind, never the message, which can name a file. */
export const { attempt, fail, succeeded, reportUncaught } = createErrorReporting({ readError: toAppError, log: api.logError });

/** Logs a failure that shows elsewhere or not at all. */
export function logFailure(error: unknown, label: string) {
  writeLog(`${label} (${toAppError(error).kind})`);
}

/** Opens the log folder in Finder, for the crash screen. */
export function openLogFolder() {
  void api.runCommand("app:logs").catch(() => {});
}

/** A part of the page that crashed, for the log. */
export const logCrash = (report: string) => writeLog(report);

/** A failing log never surfaces. */
function writeLog(line: string) {
  void api.logError(line).catch(() => {});
}
