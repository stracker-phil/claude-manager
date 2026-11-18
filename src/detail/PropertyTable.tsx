import type { Property, PropertyValue } from "../api";
import { Switch } from "../components/Switch";
import { tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";

/** A row's header: a frontmatter field's key as written (monospaced), else its label. */
export function PropertyLabel({ keyText, label, showsKey, hint }: { keyText: string; label: string; showsKey: boolean; hint?: string }) {
  return (
    <th
      scope="row"
      className={showsKey ? "properties__label properties__label--key" : "properties__label"}
      title={showsKey ? tooltip(label, hint) : hint}
    >
      {showsKey ? keyText : label}
    </th>
  );
}

/** Labelled values: the frontmatter's properties, or a settings file's, server's or hook's rows; a settings key's
 *  description shows muted below its value. */
export function PropertyTable({ rows, label }: { rows: Property[]; label: string }) {
  const define = useGlossary();
  return (
    <table className="properties" aria-label={label}>
      <tbody>
        {rows.map((row) => (
          <tr key={row.key} data-issue-field={row.key}>
            <PropertyLabel keyText={row.key} label={row.label} showsKey={!!row.showsKey} hint={define(`property:${row.key}`)} />
            <td className={row.derived ? "properties__value properties__value--derived" : "properties__value"}>
              <PropertyValueView value={row.value} label={row.label} />
              {row.description && <p className="properties__note">{row.description}</p>}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A property's value as the reading view shows it. */
export function PropertyValueView({ value, label }: { value: PropertyValue; label: string }) {
  switch (value.kind) {
    case "text":
      return value.text;
    case "code":
      return <code className="properties__code">{value.text}</code>;
    case "flag":
      return <Switch on={value.on} label={label} />;
    case "swatch":
      return (
        <span className="properties__swatch">
          {value.swatch && <span className={`swatch swatch--${value.swatch}`} aria-hidden />}
          {value.name}
        </span>
      );
    case "list":
      return (
        <ul className="properties__list">
          {value.items.map((item, index) => (
            <li key={index} className={value.code ? "properties__chip properties__chip--code" : "properties__chip"}>
              {item}
            </li>
          ))}
        </ul>
      );
    case "pairs":
      return (
        <dl className="properties__pairs">
          {value.pairs.map((pair) => (
            <div key={pair.key} className="properties__pair">
              <dt className="properties__code">{pair.key}</dt>
              <dd className={pair.masked ? "properties__masked" : "properties__code"} aria-label={pair.masked ? "Hidden" : undefined}>
                {pair.value}
              </dd>
            </div>
          ))}
        </dl>
      );
  }
}
