import type { Draft, DraftValue, FieldSpec, Property } from "../api";
import { PropertyValueView } from "../detail/PropertyTable";
import { useGlossary } from "../queries/useNavigation";
import { FieldControl, FieldMessage } from "./controls";
import { errorFor, fieldValue, type FieldErrors } from "./state";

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
            <tr key={spec.key}>
              <th scope="row" className="properties__label" title={define(`property:${spec.key}`) ?? spec.description}>
                {spec.label}
              </th>
              <td className="properties__value">
                <FieldControl spec={spec} value={value} error={error} onChange={(next) => onChange(spec.key, next)} />
                <FieldMessage error={error} />
              </td>
            </tr>
          );
        })}
        {kept.map((row) => (
          <tr key={row.key} className="properties__kept">
            <th scope="row" className="properties__label" title="Claude Manager doesn't know this field; saving keeps it as it is">
              {row.label}
            </th>
            <td className="properties__value">
              <PropertyValueView value={row.value} />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
