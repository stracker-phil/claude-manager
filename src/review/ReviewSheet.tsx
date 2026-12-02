import { useEffect, useId, useLayoutEffect, useRef } from "react";
import type { FileDiff, PlanView, ReviewLayout } from "../api";
import { Modal } from "../components/Modal";
import { setReviewLayout } from "../editing/actions";
import { useEditor } from "../editing/state";
import { DiffView } from "./DiffView";

/** A file's path, with what happens to it ("Moved from …") after it. */
export function FilePath({ file }: { file: FileDiff }) {
  return (
    <span className="review-sheet__path" title={file.path}>
      {file.displayPath}
      {file.note && <span className="review-sheet__note"> · {file.note}</span>}
    </span>
  );
}

const LAYOUTS: { layout: ReviewLayout; label: string }[] = [
  { layout: "inline", label: "Inline" },
  { layout: "sideBySide", label: "Side by Side" },
];

/** Inline / Side by Side, kept in Rust for every diff. */
export function LayoutSwitch({ layout }: { layout: ReviewLayout }) {
  return (
    <div className="segmented review-sheet__layout" role="group" aria-label="Layout">
      {LAYOUTS.map((option) => (
        <button key={option.layout} type="button" className="segmented__option" aria-pressed={layout === option.layout} onClick={() => setReviewLayout(option.layout)}>
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** ⌘↩ applies while the sheet is open. */
function useApplyKey(apply: () => unknown) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || !(e.metaKey || e.ctrlKey)) return;
      e.preventDefault();
      void apply();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [apply]);
}

interface ReviewProps {
  plan: PlanView;
  busy: boolean;
  onApply: () => unknown;
  /** Esc and the button left of Apply: back to the editor or the operation's sheet. */
  onBack: () => void;
  backLabel: string;
  /** The primary button: Apply unless the change has a name of its own. */
  applyLabel?: string;
}

/** The review (ADR 0015): each file as a diff, opened at the first change; a file an operation creates, copies
 *  or moves says so beside its path. */
export function ReviewSheet({ plan, busy, onApply, onBack, backLabel, applyLabel = "Apply" }: ReviewProps) {
  const layout = useEditor((s) => s.layout);
  const titleId = useId();
  const body = useRef<HTMLDivElement>(null);
  useApplyKey(onApply);
  useLayoutEffect(() => body.current?.focus(), []);
  useLayoutEffect(() => {
    body.current?.querySelector("[data-first-change]")?.scrollIntoView?.({ block: "center" });
  }, [plan.id, layout]);
  const footnote = plan.changed ? plan.cost?.text : "Nothing changed";
  const single = plan.files.length === 1 ? plan.files[0] : null;
  return (
    <Modal onClose={onBack} labelledBy={titleId} className="review-sheet">
      <header className="review-sheet__head">
        <div className="review-sheet__titles">
          <h2 id={titleId}>{plan.summary}</h2>
          {single ? (
            <FilePath file={single} />
          ) : (
            <p className="review-sheet__path">{plan.files.length} files</p>
          )}
        </div>
        <LayoutSwitch layout={layout} />
      </header>
      <div ref={body} className="review-sheet__body scroller" tabIndex={0} aria-label="Changes">
        {plan.files.map((file) => (
          <section key={file.path} className="review-sheet__file" aria-label={file.displayPath}>
            {!single && (
              <h3 className="review-sheet__file-head">
                <FilePath file={file} />
              </h3>
            )}
            <DiffView file={file} layout={layout} />
          </section>
        ))}
      </div>
      <footer className="review-sheet__foot">
        <p className="review-sheet__cost">{footnote}</p>
        <button type="button" className="btn" onClick={onBack} title={`${backLabel} (⎋)`}>
          {backLabel}
        </button>
        <button type="button" className="btn btn--primary" disabled={!plan.changed || busy} onClick={() => void onApply()} title={`${applyLabel} (⌘↵)`}>
          {applyLabel}
        </button>
      </footer>
    </Modal>
  );
}
