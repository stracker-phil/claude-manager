import { ReviewSheet } from "../review/ReviewSheet";
import { applyRemoval, cancelRemoval, useRemoval } from "./removal";

/** The review of Remove…, while one is open. */
export function RemovalHost() {
  const review = useRemoval((s) => s.review);
  const busy = useRemoval((s) => s.busy);
  if (!review) return null;
  return <ReviewSheet plan={review} busy={busy} onApply={applyRemoval} onBack={cancelRemoval} backLabel="Cancel" applyLabel="Remove" />;
}
