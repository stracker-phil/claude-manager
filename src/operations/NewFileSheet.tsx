import type { NewFileForm, NewFileRequest } from "../api";
import { SheetFrame, SheetRow } from "./SheetParts";
import { shownError, useOperations } from "./state";

/** New File (⌥⌘N): an empty file in the folder Files mode showed. */
export function NewFileSheet({ form, request }: { form: NewFileForm; request: NewFileRequest }) {
  const update = useOperations((s) => s.update);
  const check = useOperations((s) => s.check);
  const touched = useOperations((s) => s.touched);
  const nameError = shownError({ check, touched }, "name") ?? shownError({ check, touched }, "place");
  return (
    <SheetFrame title="New File" action="Create" targetVerb="Creates">
      <SheetRow label="In">
        <p className="operation-row__value" title={form.folder}>
          {form.displayFolder}
        </p>
      </SheetRow>
      <SheetRow label="Name" error={nameError}>
        <input
          className={`edit-control${nameError ? " edit-control--invalid" : ""}`}
          aria-label="Name"
          aria-invalid={!!nameError || undefined}
          value={request.name}
          placeholder="notes.md"
          spellCheck={false}
          autoFocus
          onChange={(e) => update({ name: e.target.value })}
        />
      </SheetRow>
    </SheetFrame>
  );
}
