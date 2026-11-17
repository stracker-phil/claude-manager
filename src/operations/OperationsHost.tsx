import { useEffect } from "react";
import { ReviewSheet } from "../review/ReviewSheet";
import { applyOperation, backToSheet, checkSheet } from "./actions";
import { NewFileSheet } from "./NewFileSheet";
import { NewItemSheet } from "./NewItemSheet";
import { useOperations } from "./state";
import { TransferSheet } from "./TransferSheet";

/** How long typing pauses before Rust checks the sheet again. */
const CHECK_DELAY_MS = 150;

/** Rust checks the sheet's request again shortly after it changes; a check for an older request is dropped. */
function useSheetCheck() {
  const request = useOperations((s) => s.sheet?.request);
  useEffect(() => {
    const sheet = useOperations.getState().sheet;
    if (!sheet) return;
    const timer = setTimeout(() => {
      checkSheet(sheet).then(
        (check) => {
          if (useOperations.getState().sheet?.request === sheet.request) useOperations.getState().setCheck(check, sheet.request);
        },
        () => {},
      );
    }, CHECK_DELAY_MS);
    return () => clearTimeout(timer);
  }, [request]);
}

/** The open operation's sheet, or the review of its plan. */
export function OperationsHost() {
  const sheet = useOperations((s) => s.sheet);
  const review = useOperations((s) => s.review);
  const busy = useOperations((s) => s.busy);
  useSheetCheck();
  if (!sheet) return null;
  if (review) return <ReviewSheet plan={review} busy={busy} onApply={applyOperation} onBack={backToSheet} backLabel="Back" />;
  switch (sheet.kind) {
    case "newItem":
      return <NewItemSheet form={sheet.form} request={sheet.request} />;
    case "newFile":
      return <NewFileSheet form={sheet.form} request={sheet.request} />;
    case "transfer":
      return <TransferSheet form={sheet.form} request={sheet.request} />;
  }
}
