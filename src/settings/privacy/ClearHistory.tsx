import { api } from "../../api";
import { attempt } from "../../state/attempt";
import { toast, confirm } from "../../lib/feedback";

/** Clear History: after the question, drops every change the history keeps; files stay as they are. */
export function ClearHistory({ disabled }: { disabled: boolean }) {
  const clear = async () => {
    const confirmed = await confirm({
      title: "Clear the history?",
      text: "The changes made so far can no longer be reverted. Claude Code's files stay as they are.",
      action: "Clear History",
    });
    if (!confirmed) return;
    if (await attempt(api.clearHistory(), "Could not clear the history")) toast("success", "Cleared the history");
  };
  return (
    <button type="button" className="btn" disabled={disabled} onClick={() => void clear()}>
      Clear History…
    </button>
  );
}
