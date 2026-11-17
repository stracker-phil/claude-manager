import type { ItemType, NewItemForm, NewItemRequest } from "../api";
import { TokenField } from "../editing/TokenField";
import { PlaceSelect, SheetFrame, SheetRow } from "./SheetParts";
import { shownError, useOperations } from "./state";

/** New Item (⌘N): type, location, name, and a description (a rule: the globs it applies to). Every row keeps its
 *  place for every type; the ones a type doesn't use turn off. */
export function NewItemSheet({ form, request }: { form: NewItemForm; request: NewItemRequest }) {
  const update = useOperations((s) => s.update);
  const check = useOperations((s) => s.check);
  const touched = useOperations((s) => s.touched);
  const claudeMd = request.type === "claudeMd";
  const rule = request.type === "rule";
  // A CLAUDE.md file has no name or description, so their errors never show.
  const errorFor = (field: string) => (claudeMd ? undefined : shownError({ check, touched }, field));
  const nameError = errorFor("name");
  const placeError = shownError({ check, touched }, "place");
  const descriptionError = errorFor(rule ? "paths" : "description");
  return (
    <SheetFrame title="New Item" action="Create" targetVerb="Creates">
      <SheetRow label="Type">
        <select className="edit-control" aria-label="Type" value={request.type} onChange={(e) => update({ type: e.target.value as ItemType })}>
          {form.types.map((choice) => (
            <option key={choice.type} value={choice.type}>
              {choice.label}
            </option>
          ))}
        </select>
      </SheetRow>
      <SheetRow label="Location" error={placeError}>
        <PlaceSelect places={form.places} value={request.place} claudeMd={claudeMd} invalid={!!placeError} onChange={(place) => update({ place })} />
      </SheetRow>
      <SheetRow label="Name" error={nameError}>
        <input
          className={`edit-control${nameError ? " edit-control--invalid" : ""}`}
          aria-label="Name"
          aria-invalid={!!nameError || undefined}
          value={claudeMd ? "" : request.name}
          placeholder={claudeMd ? "Named by its location" : "release-notes"}
          disabled={claudeMd}
          spellCheck={false}
          autoFocus
          onChange={(e) => update({ name: e.target.value })}
        />
      </SheetRow>
      <SheetRow label={rule ? "Applies to" : "Description"} error={descriptionError}>
        {rule ? (
          <TokenField items={request.paths} label="Applies to" commaSeparated={false} invalid={!!descriptionError} onChange={(paths) => update({ paths })} />
        ) : (
          <input
            className={`edit-control${descriptionError ? " edit-control--invalid" : ""}`}
            aria-label="Description"
            aria-invalid={!!descriptionError || undefined}
            value={claudeMd ? "" : request.description}
            placeholder={claudeMd ? "Loaded in every session" : "What it does and when Claude should use it"}
            disabled={claudeMd}
            onChange={(e) => update({ description: e.target.value })}
          />
        )}
      </SheetRow>
    </SheetFrame>
  );
}
