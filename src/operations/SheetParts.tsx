import { AlertTriangle } from "lucide-react";
import { useId, type FormEvent, type ReactNode } from "react";
import type { PlaceInfo, PlaceRef } from "../api";
import { Modal } from "../components/Modal";
import { closeSheet, reviewSheet } from "./actions";
import { canReview, useOperations } from "./state";

/** A place as a `<select>` value. */
const placeKey = (place: PlaceRef | null) => (place ? `${place.kind}:${place.root}` : "");

/** An operation's sheet: the title, its rows, the file it makes and what to know, Cancel (Esc) and the button that
 *  opens the review (↩). */
export function SheetFrame({ title, action, targetVerb, children }: {
  title: string;
  /** The primary button: `Create`, `Duplicate`, …. */
  action: string;
  /** Before the target path: `Creates`, `Moves to`. */
  targetVerb: string;
  children: ReactNode;
}) {
  const titleId = useId();
  const check = useOperations((s) => s.check);
  const ready = useOperations(canReview);
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (ready) void reviewSheet();
  };
  return (
    <Modal onClose={closeSheet} labelledBy={titleId} className="operation-sheet">
      <form className="operation-sheet__form" onSubmit={submit}>
        <h2 id={titleId}>{title}</h2>
        <div className="operation-sheet__rows">{children}</div>
        <p className="operation-sheet__target" title={check?.target ?? undefined}>
          {check?.target ? (
            <>
              <span className="operation-sheet__verb">{targetVerb}</span> {check.target}
            </>
          ) : (
            " "
          )}
        </p>
        <p className="operation-sheet__warning" role={check?.warning ? "status" : undefined}>
          {check?.warning && (
            <>
              <AlertTriangle size={13} aria-hidden /> <span>{check.warning}</span>
            </>
          )}
        </p>
        <div className="sheet__actions">
          <button type="button" className="btn" onClick={closeSheet}>
            Cancel
          </button>
          <button type="submit" className="btn btn--primary" disabled={!ready}>
            {action}
          </button>
        </div>
      </form>
    </Modal>
  );
}

/** A labelled row with Rust's error for its field below the control; the error line keeps its height. */
export function SheetRow({ label, error, children }: { label: string; error?: string; children: ReactNode }) {
  return (
    <div className="operation-row">
      <span className="operation-row__label">{label}</span>
      <div className="operation-row__control">
        {children}
        <p className="operation-row__error" role={error ? "alert" : undefined}>
          {error ?? " "}
        </p>
      </div>
    </div>
  );
}

/** The places as a menu; places only a CLAUDE.md file goes to are off for other types. */
export function PlaceSelect({ places, value, claudeMd, invalid, onChange }: {
  places: PlaceInfo[];
  value: PlaceRef | null;
  claudeMd: boolean;
  invalid: boolean;
  onChange: (place: PlaceRef) => void;
}) {
  return (
    <select
      className={`edit-control${invalid ? " edit-control--invalid" : ""}`}
      aria-label="Location"
      aria-invalid={invalid || undefined}
      value={placeKey(value)}
      onChange={(e) => {
        const chosen = places.find((info) => placeKey(info.place) === e.target.value);
        if (chosen) onChange(chosen.place);
      }}
    >
      {places.map((info) => (
        <option key={placeKey(info.place)} value={placeKey(info.place)} disabled={info.claudeMdOnly && !claudeMd} title={info.displayPath}>
          {info.label}
        </option>
      ))}
    </select>
  );
}
