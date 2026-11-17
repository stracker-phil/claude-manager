import { useEffect, useId, useLayoutEffect, useRef } from "react";
import type { PlanView, ReviewLayout } from "../api";
import { Modal } from "../components/Modal";
import { applyReview, backToEditor, setReviewLayout } from "./actions";
import { DiffView } from "./DiffView";
import { useEditor } from "./state";

const LAYOUTS: { layout: ReviewLayout; label: string }[] = [
  { layout: "inline", label: "Inline" },
  { layout: "sideBySide", label: "Side by Side" },
];

/** Shows the plan the editor asked for, while there is one. */
export function ReviewHost() {
  const review = useEditor((s) => s.review);
  return review ? <ReviewSheet plan={review} /> : null;
}

/** ⌘↩ applies while the sheet is open. */
function useApplyKey() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || !(e.metaKey || e.ctrlKey)) return;
      e.preventDefault();
      void applyReview();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

/** The review (ADR 0015): the whole file as a diff, opened at the first change. */
function ReviewSheet({ plan }: { plan: PlanView }) {
  const layout = useEditor((s) => s.layout);
  const busy = useEditor((s) => s.busy);
  const titleId = useId();
  const body = useRef<HTMLDivElement>(null);
  useApplyKey();
  useLayoutEffect(() => body.current?.focus(), []);
  useLayoutEffect(() => {
    body.current?.querySelector("[data-first-change]")?.scrollIntoView?.({ block: "center" });
  }, [plan.id, layout]);
  const footnote = plan.changed ? plan.cost?.text : "Nothing changed";
  return (
    <Modal onClose={backToEditor} labelledBy={titleId} className="review-sheet">
      <header className="review-sheet__head">
        <div className="review-sheet__titles">
          <h2 id={titleId}>{plan.summary}</h2>
          {plan.files.map((file) => (
            <p key={file.path} className="review-sheet__path" title={file.path}>
              {file.displayPath}
            </p>
          ))}
        </div>
        <div className="segmented review-sheet__layout" role="group" aria-label="Layout">
          {LAYOUTS.map((option) => (
            <button
              key={option.layout}
              type="button"
              className="segmented__option"
              aria-pressed={layout === option.layout}
              onClick={() => setReviewLayout(option.layout)}
            >
              {option.label}
            </button>
          ))}
        </div>
      </header>
      <div ref={body} className="review-sheet__body scroller" tabIndex={0} aria-label="Changes">
        {plan.files.map((file) => (
          <DiffView key={file.path} file={file} layout={layout} />
        ))}
      </div>
      <footer className="review-sheet__foot">
        <p className="review-sheet__cost">{footnote}</p>
        <button type="button" className="btn" onClick={backToEditor} title="Back to Editor (⎋)">
          Back to Editor
        </button>
        <button type="button" className="btn btn-primary" disabled={!plan.changed || busy} onClick={() => void applyReview()} title="Apply (⌘↵)">
          Apply
        </button>
      </footer>
    </Modal>
  );
}
