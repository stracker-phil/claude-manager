import { PopUpButton, SheetForm, type FieldControlProps } from "@burrow/ui";
import { AlertTriangle } from "lucide-react";
import type { InputHTMLAttributes, ReactNode } from "react";
import type { PlaceInfo, PlaceRef } from "../api";
import { closeSheet, reviewSheet } from "./actions";
import { canReview, useOperations } from "./state";

/** A place as a pop-up value. */
const placeKey = (place: PlaceRef | null) => (place ? `${place.kind}:${place.root}` : "");

/** An operation's sheet: its fields, the file it makes and what to know. */
export function SheetFrame({ title, action, targetVerb, children }: {
  title: string;
  /** The primary button: `Create`, `Duplicate`, …. */
  action: string;
  /** Before the target path: `Creates`, `Moves to`. */
  targetVerb: string;
  children: ReactNode;
}) {
  const check = useOperations((s) => s.check);
  const ready = useOperations(canReview);
  return (
    <SheetForm
      title={title}
      action={action}
      className="operation-sheet"
      canSubmit={ready}
      onSubmit={() => reviewSheet()}
      onCancel={closeSheet}
    >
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
    </SheetForm>
  );
}

export function SheetInput({ control, onChange, ...input }: {
  control: FieldControlProps;
  onChange: (value: string) => void;
} & Pick<InputHTMLAttributes<HTMLInputElement>, "value" | "placeholder" | "disabled" | "spellCheck" | "autoFocus">) {
  const invalid = control["aria-invalid"] ? " edit-control--invalid" : "";
  return <input {...control} {...input} className={`edit-control${invalid}`} onChange={(e) => onChange(e.target.value)} />;
}

/** The places as a pop-up; places only a CLAUDE.md file goes to are listed but off for other types. */
export function PlaceSelect({ places, value, claudeMd, control, onChange }: {
  places: PlaceInfo[];
  value: PlaceRef | null;
  claudeMd: boolean;
  control: FieldControlProps;
  onChange: (place: PlaceRef) => void;
}) {
  return (
    <PopUpButton
      {...control}
      className="edit-popup"
      value={placeKey(value)}
      placeholder="Choose a location"
      options={places.map((info) => ({ value: placeKey(info.place), label: info.label, title: info.displayPath, disabled: info.claudeMdOnly && !claudeMd }))}
      onChange={(key) => {
        const chosen = places.find((info) => placeKey(info.place) === key);
        if (chosen) onChange(chosen.place);
      }}
    />
  );
}
