import { toast } from "@burrow/ui";
import { useApiEvent } from "../lib/useApiEvent";
import { ReviewSheet } from "../review/ReviewSheet";
import { applyRevert, backInHistory } from "./actions";
import { ChangesSheet } from "./ChangesSheet";
import { HistorySheet } from "./HistorySheet";
import { useHistory } from "./state";

/** Says so when a change was applied but couldn't be kept in the history (`history_failed`). */
function useHistoryFailures() {
  useApiEvent("history_failed", (message) => toast("error", message));
}

/** The open file's history, Show Changes, or the review of a revert. */
export function HistoryHost() {
  const file = useHistory((s) => s.file);
  const changes = useHistory((s) => s.changes);
  const review = useHistory((s) => s.review);
  const busy = useHistory((s) => s.busy);
  useHistoryFailures();
  if (!file) return null;
  if (review) return <ReviewSheet plan={review} busy={busy} onApply={applyRevert} onBack={backInHistory} backLabel="Back" />;
  if (changes) return <ChangesSheet entry={changes.entry} diff={changes.diff} busy={busy} />;
  return <HistorySheet file={file} busy={busy} />;
}
