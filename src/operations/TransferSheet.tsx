import type { Operation, TransferForm, TransferRequest } from "../api";
import { PlaceSelect, SheetFrame, SheetRow } from "./SheetParts";
import { shownError, useOperations } from "./state";

const TARGET_VERB: Record<Operation, string> = {
  duplicate: "Copies to",
  move: "Moves to",
  rename: "Renames to",
  convert: "Becomes",
};

/** Duplicate, Move…, Rename… and Convert to Skill: where it goes (Duplicate, Move) and its name (all but Move). */
export function TransferSheet({ form, request }: { form: TransferForm; request: TransferRequest }) {
  const update = useOperations((s) => s.update);
  const check = useOperations((s) => s.check);
  const touched = useOperations((s) => s.touched);
  const nameError = shownError({ check, touched }, "name");
  const placeError = shownError({ check, touched }, "place");
  const choosesPlace = form.places.length > 0;
  return (
    <SheetFrame title={form.title} action={form.action} targetVerb={TARGET_VERB[form.operation]}>
      {choosesPlace && (
        <SheetRow label="Location" error={placeError}>
          <PlaceSelect places={form.places} value={request.place} claudeMd invalid={!!placeError} onChange={(place) => update({ place })} />
        </SheetRow>
      )}
      {form.nameEditable && (
        <SheetRow label="Name" error={nameError ?? (choosesPlace ? undefined : placeError)}>
          <input
            className={`edit-control${nameError ? " edit-control--invalid" : ""}`}
            aria-label="Name"
            aria-invalid={!!nameError || undefined}
            value={request.name}
            spellCheck={false}
            autoFocus
            onChange={(e) => update({ name: e.target.value })}
          />
        </SheetRow>
      )}
    </SheetFrame>
  );
}
