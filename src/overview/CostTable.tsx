import type { CostRow } from "../api";
import { GlyphIcon } from "../lib/icons";
import { useList } from "../list/state";

/** The row's name: a button that selects its sidebar group, plain text for the core. */
function CostRowName({ row }: { row: CostRow }) {
  const showGroup = useList((s) => s.showGroup);
  const { key } = row;
  if (key === null) return <span className="cost-table__label">{row.label}</span>;
  return (
    <button type="button" className="cost-table__link" onClick={() => showGroup(row.mode, key)}>
      {row.icon && <GlyphIcon icon={row.icon} size={14} />}
      <span className="cost-table__label">{row.label}</span>
    </button>
  );
}

/** One row per group; a row with a key selects that group in the sidebar. */
export function CostTable({ title, rows }: { title: string; rows: CostRow[] }) {
  return (
    <section className="detail-section" aria-label={title}>
      <h3 className="detail-section__title">{title}</h3>
      <table className="cost-table">
        <thead>
          <tr>
            <th scope="col" className="cost-table__name">
              Name
            </th>
            <th scope="col">Items</th>
            <th scope="col">Every session</th>
            <th scope="col">When used</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.key ?? row.label} className={`cost-table__row${row.dimmed ? " cost-table__row--dimmed" : ""}`}>
              <th scope="row" className="cost-table__name">
                <CostRowName row={row} />
              </th>
              <td>{row.items}</td>
              <td>{row.everySession}</td>
              <td>{row.whenUsed}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
