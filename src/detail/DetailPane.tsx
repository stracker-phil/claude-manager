import type { ListView } from "../api";
import { useList } from "../list/state";

/** The selected row's name and detail while the list shows it, else a note on what the sidebar selection
 *  shows. */
export function DetailPane({ view }: { view: ListView | undefined }) {
  const row = useList((s) => s.selectedRow);
  const selected = useList((s) => s.selected);
  const sidebar = useList((s) => s.sidebar);
  const shown = !!view?.sections.some((section) => section.rows.some((candidate) => candidate.id === selected));
  if (row && row.id === selected && shown) {
    return (
      <div className="detail-head">
        <h2 className="detail-head__title">{row.name}</h2>
        {row.detail && <p className="detail-head__detail">{row.detail}</p>}
      </div>
    );
  }
  if (sidebar.kind === "sessionPreview") {
    return <p className="empty-state">What a new session starts with, in order, shows here.</p>;
  }
  return <p className="empty-state">Select an item to see what it loads and what it costs.</p>;
}
