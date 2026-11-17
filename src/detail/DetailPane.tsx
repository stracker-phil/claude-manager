import { toAppError, type ImportEntry, type ListView } from "../api";
import { findRow } from "../list/rows";
import { useList } from "../list/state";
import { useItemDetail } from "../queries/useItemDetail";
import { ItemDetailView } from "./ItemDetailView";
import { useShownRow } from "./useShownRow";

/** The selected row's detail while the list shows it, else a note on what the sidebar selection shows. */
export function DetailPane({ view }: { view: ListView | undefined }) {
  const row = useShownRow(view);
  const sidebar = useList((s) => s.sidebar);
  if (row) return <ShownDetail id={row.id} view={view} />;
  if (sidebar.kind === "sessionPreview") {
    return <p className="empty-state">What a new session starts with, in order, shows here.</p>;
  }
  return <p className="empty-state">Select an item to see what it loads and what it costs.</p>;
}

function ShownDetail({ id, view }: { id: string; view: ListView | undefined }) {
  const { data: detail, error } = useItemDetail(id);
  const mode = useList((s) => s.mode);
  const select = useList((s) => s.select);
  // An import's row in Sources and Types mode, its file's row in Files mode; sorted by cost the list has neither.
  const importRow = (entry: ImportEntry) => findRow(view, mode === "files" ? entry.fileRowId : entry.rowId);
  if (error && detail?.id !== id) {
    const { kind, message } = toAppError(error);
    return <p className="empty-state">{kind === "not_found" ? "This is no longer in the environment." : message}</p>;
  }
  if (!detail) return null;
  return <ItemDetailView detail={detail} importRow={importRow} onSelectRow={select} />;
}
