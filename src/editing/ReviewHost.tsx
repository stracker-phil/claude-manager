import { ReviewSheet } from "../review/ReviewSheet";
import { applyReview, backToEditor } from "./actions";
import { useEditor } from "./state";

/** Shows the plan the editor asked for, while there is one. */
export function ReviewHost() {
  const review = useEditor((s) => s.review);
  const busy = useEditor((s) => s.busy);
  return review ? <ReviewSheet plan={review} busy={busy} onApply={applyReview} onBack={backToEditor} backLabel="Back to Editor" /> : null;
}
