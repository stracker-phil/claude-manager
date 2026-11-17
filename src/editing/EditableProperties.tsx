import type { Draft, DraftValue, FieldSpec, Property } from "../api";
import { PropertyLabel, PropertyValueView } from "../detail/PropertyTable";
import { useGlossary } from "../queries/useNavigation";
import { FieldControl, FieldMessage } from "./controls";
import { errorFor, fieldValue, issuesFor, type FieldErrors } from "./state";

/** The property table as in reading, each value an editor; fields the schema doesn't know show as they are. */
export function EditableProperties({ specs, kept, draft, errors, onChange }: {
  specs: FieldSpec[];
  kept: Property[];
  draft: Draft;
  errors: FieldErrors;
  onChange: (key: string, value: DraftValue) => void;
}) {
  const define = useGlossary();
  return (
    <table className="properties properties--editing" aria-label="Properties">
      <tbody>
        {specs.map((spec) => {
          const value = fieldValue(draft, spec.key);
          if (!value) return null;
          const error = errorFor(errors, spec.key);
          return (
            <tr key={spec.key} data-issue-field={spec.key}>
              <PropertyLabel keyText={spec.key} label={spec.label} showsKey hint={define(`property:${spec.key}`) ?? spec.description} />
              <td className="properties__value">
                <FieldControl spec={spec} value={value} error={error} onChange={(next) => onChange(spec.key, next)} />
                <FieldMessage error={error} issues={issuesFor(errors.check, spec.key)} />
              </td>
            </tr>
          );
        })}
        {kept.map((row) => (
          <tr key={row.key} className="properties__kept" data-issue-field={row.key}>
            <PropertyLabel keyText={row.key} label={row.label} showsKey={!!row.showsKey} hint="Claude Manager doesn't know this field; saving keeps it as it is" />
            <td className="properties__value">
              <PropertyValueView value={row.value} label={row.label} />
              <FieldMessage error={undefined} issues={issuesFor(errors.check, row.key)} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
