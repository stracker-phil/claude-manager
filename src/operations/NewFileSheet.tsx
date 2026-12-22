import { FormField } from "@burrow/ui";
import type { NewFileForm, NewFileRequest } from "../api";
import { SheetFrame, SheetInput } from "./SheetParts";
import { shownError, useOperations } from "./state";

/** New File (⌥⌘N): an empty file in the folder Files mode showed. */
export function NewFileSheet({ form, request }: { form: NewFileForm; request: NewFileRequest }) {
  const update = useOperations((s) => s.update);
  const check = useOperations((s) => s.check);
  const touched = useOperations((s) => s.touched);
  const nameError = shownError({ check, touched }, "name") ?? shownError({ check, touched }, "place");
  return (
    <SheetFrame title="New File" action="Create" targetVerb="Creates">
      <FormField label="In">
        {({ id }) => (
          <p id={id} className="operation-sheet__folder" title={form.folder}>
            {form.displayFolder}
          </p>
        )}
      </FormField>
      <FormField label="Name" error={nameError}>
        {(control) => <SheetInput control={control} value={request.name} placeholder="notes.md" spellCheck={false} autoFocus onChange={(name) => update({ name })} />}
      </FormField>
    </SheetFrame>
  );
}
