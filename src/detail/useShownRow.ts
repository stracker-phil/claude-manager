import type { ListRow, ListView } from "../api";
import { findRow } from "../list/rows";
import { useList } from "../list/state";

/** The selected row while the list shows it; the detail shows nothing for a row that went away. */
export function useShownRow(view: ListView | undefined): ListRow | null {
  const row = useList((s) => s.selectedRow);
  const selected = useList((s) => s.selected);
  return row && row.id === selected && findRow(view, selected) ? row : null;
}
