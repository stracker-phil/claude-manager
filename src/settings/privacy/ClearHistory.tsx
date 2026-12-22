import { api, toAppError } from "../../api";
import { confirm } from "@burrow/ui";
import { toast } from "../../lib/feedback";

/** Clear History: after the question, drops every change the history keeps; files stay as they are. */
export function ClearHistory({ disabled }: { disabled: boolean }) {
  const clear = async () => {
    const cleared = await confirm({
      title: "Clear the history?",
      text: "The changes made so far can no longer be reverted. Claude Code's files stay as they are.",
      action: "Clear History",
      run: () => api.clearHistory().catch((error: unknown) => Promise.reject(new Error(toAppError(error).message))),
    });
    if (cleared) toast("success", "Cleared the history");
  };
  return (
    <button type="button" className="btn" disabled={disabled} onClick={() => void clear()}>
      Clear History…
    </button>
  );
}
