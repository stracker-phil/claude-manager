import type { Property, PropertyValue } from "../api";
import { useGlossary } from "../queries/useNavigation";

/** Labelled values: the frontmatter's properties, or a settings file's, server's or hook's rows. */
export function PropertyTable({ rows, label }: { rows: Property[]; label: string }) {
  const define = useGlossary();
  return (
    <table className="properties" aria-label={label}>
      <tbody>
        {rows.map((row) => (
          <tr key={row.key}>
            <th scope="row" className="properties__label" title={define(`property:${row.key}`)}>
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

/** A property's value as the reading view shows it. */
export function PropertyValueView({ value }: { value: PropertyValue }) {
  switch (value.kind) {
    case "text":
      return value.text;
    case "code":
      return <code className="properties__code">{value.text}</code>;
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
