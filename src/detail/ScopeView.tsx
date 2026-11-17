import type { ScopeSummary } from "../api";

/** The selected sidebar group's summary while no row is shown: a plugin's facts. */
export function ScopeView({ scope }: { scope: ScopeSummary }) {
  return (
    <article className="detail" aria-label={scope.title}>
      <header className="detail-head">
        <h2 className="detail-head__title" title={scope.title}>
          {scope.title}
        </h2>
        {scope.lead && <p className="detail-head__lead">{scope.lead}</p>}
      </header>
      <table className="properties" aria-label="Plugin">
        <tbody>
          {scope.facts.map((fact) => (
            <tr key={fact.label}>
              <th scope="row" className="properties__label">
                {fact.label}
              </th>
              <td className="properties__value">{fact.code ? <code className="properties__code">{fact.value}</code> : fact.value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </article>
  );
}
