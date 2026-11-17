import { useId, useLayoutEffect, useRef } from "react";
import type { FileDiff, HistoryEntry } from "../api";
import { Modal } from "../components/Modal";
import { useEditor } from "../editing/state";
import { DiffView } from "../review/DiffView";
import { FilePath, LayoutSwitch } from "../review/ReviewSheet";
import { backInHistory, reviewRevert } from "./actions";

interface Props {
  entry: HistoryEntry;
  diff: FileDiff;
  busy: boolean;
}

/** Show Changes from the history: what the file held before the change, compared with what it holds now, opened at
 *  the first difference; Revert… plans undoing the change. */
export function ChangesSheet({ entry, diff, busy }: Props) {
  const layout = useEditor((s) => s.layout);
  const titleId = useId();
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => body.current?.focus(), []);
  useLayoutEffect(() => {
    body.current?.querySelector("[data-first-change]")?.scrollIntoView?.({ block: "center" });
  }, [diff, layout]);
  const same = diff.added === 0 && diff.removed === 0;
  return (
    <Modal onClose={backInHistory} labelledBy={titleId} className="review-sheet">
      <header className="review-sheet__head">
        <div className="review-sheet__titles">
          <h2 id={titleId}>{entry.summary}</h2>
          <FilePath file={diff} />
        </div>
        <LayoutSwitch layout={layout} />
      </header>
      <div ref={body} className="review-sheet__body scroller" tabIndex={0} aria-label="Changes">
        <DiffView file={diff} layout={layout} />
      </div>
      <footer className="review-sheet__foot">
        <p className="review-sheet__cost">{same ? "The file holds what it held before this change" : entry.when}</p>
        <button type="button" className="btn" onClick={backInHistory} title="Back (⎋)">
          Back
        </button>
        <button type="button" className="btn" disabled={busy} onClick={() => void reviewRevert(entry)}>
          Revert…
        </button>
      </footer>
    </Modal>
  );
}
