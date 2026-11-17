import { CornerDownRight } from "lucide-react";
import type { ImportEntry, ListRow } from "../api";
import { indentStyle } from "../lib/indent";
import { useGlossary } from "../queries/useNavigation";

/** The files the item imports, nested ones below their parent; a click selects the import's row while the list
 *  shows one (sorted by cost it shows none). */
export function ImportList({ imports, rowOf, onSelect }: {
  imports: ImportEntry[];
  rowOf: (entry: ImportEntry) => ListRow | undefined;
  onSelect: (row: ListRow) => void;
}) {
  const define = useGlossary();
  return (
    <section className="detail-section" aria-label="Imports">
      <h3 className="detail-section__title" title={define("import")}>
        Imports
      </h3>
      <ul className="imports">
        {imports.map((entry) => (
          <li key={entry.rowId}>
            <ImportRow entry={entry} row={rowOf(entry)} onSelect={onSelect} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function ImportRow({ entry, row, onSelect }: { entry: ImportEntry; row: ListRow | undefined; onSelect: (row: ListRow) => void }) {
  return (
    <button
      type="button"
      className={`imports__row${entry.problem ? " imports__row--broken" : ""}`}
      style={indentStyle(entry.depth)}
      title={entry.displayPath}
      disabled={!row}
      onClick={() => row && onSelect(row)}
    >
      <CornerDownRight size={13} aria-hidden />
      <span className="imports__reference">{entry.reference}</span>
      <span className="imports__detail">{entry.problem ?? entry.displayPath}</span>
      <span className="imports__figure">{entry.figure}</span>
    </button>
  );
}
