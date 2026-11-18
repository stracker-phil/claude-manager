import type { ScopeSummary } from "../api";
import { DetailHead } from "./DetailHead";

/** The selected sidebar group's summary while no row is shown: what it is, its items and their cost, a plugin's
 *  facts and the files it reads. */
export function ScopeView({ scope }: { scope: ScopeSummary }) {
  return (
    <article className="detail" aria-label={scope.title}>
      <DetailHead kind={scope.kind} title={scope.title}>
        {scope.lead && <p className="detail-head__lead">{scope.lead}</p>}
      </DetailHead>
      <table className="properties" aria-label={scope.kind}>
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
      {scope.files && scope.files.length > 0 && (
        <section className="detail-section" aria-label="Files">
          <h3 className="detail-section__title">Files</h3>
          <ul className="scope-files">
            {scope.files.map((file) => (
              <li key={file} className="scope-files__file" title={file}>
                {file}
              </li>
            ))}
          </ul>
        </section>
      )}
    </article>
  );
}
