import { FormField, PopUpButton } from "@burrow/ui";
import type { ItemType, NewItemForm, NewItemRequest } from "../api";
import { TokenField } from "../editing/TokenField";
import { PlaceSelect, SheetFrame, SheetInput } from "./SheetParts";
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
  return (
    <SheetFrame title="New Item" action="Create" targetVerb="Creates">
      <FormField label="Type">
        {(control) => (
          <PopUpButton
            {...control}
            className="edit-popup"
            value={request.type}
            options={form.types.map((choice) => ({ value: choice.type, label: choice.label }))}
            onChange={(type: ItemType) => update({ type })}
          />
        )}
      </FormField>
      <FormField label="Location" error={shownError({ check, touched }, "place")}>
        {(control) => <PlaceSelect control={control} places={form.places} value={request.place} claudeMd={claudeMd} onChange={(place) => update({ place })} />}
      </FormField>
      <FormField label="Name" error={errorFor("name")}>
        {(control) => (
          <SheetInput
            control={control}
            value={claudeMd ? "" : request.name}
            placeholder={claudeMd ? "Named by its location" : "release-notes"}
            disabled={claudeMd}
            spellCheck={false}
            autoFocus
            onChange={(name) => update({ name })}
          />
        )}
      </FormField>
      <FormField label={rule ? "Applies to" : "Description"} error={errorFor(rule ? "paths" : "description")}>
        {(control) =>
          rule ? (
            <TokenField control={control} items={request.paths} label="Applies to" commaSeparated={false} onChange={(paths) => update({ paths })} />
          ) : (
            <SheetInput
              control={control}
              value={claudeMd ? "" : request.description}
              placeholder={claudeMd ? "Loaded in every session" : "What it does and when Claude should use it"}
              disabled={claudeMd}
              onChange={(description) => update({ description })}
            />
          )
        }
      </FormField>
    </SheetFrame>
  );
}
