import type { ReactNode } from "react";
import type { Link, ListRow, ListView } from "../api";
import { indentStyle } from "../lib/indent";
import { findRow } from "../list/rows";
import { useList } from "../list/state";

/** The list's row a link points to, while the list shows it. */
export type RowOf = (link: Link) => ListRow | undefined;

/** Looks up a link's row in the current mode: its item row, or its file row in Files mode. */
export function useLinkRow(view: ListView | undefined): RowOf {
  const mode = useList((s) => s.mode);
  return (link) => findRow(view, (mode === "files" ? link.places.file : link.places.item) ?? null);
}

/** A React key for a link, unique among the links of one list. */
export function linkKey(link: Link): string {
  return `${link.places.item ?? ""}|${link.places.file ?? ""}`;
}

/** A row of the overview or the preview that selects its list row; off while the list doesn't show it. */
export function LinkRow({ link, row, figure, depth = 0, hideDetail = false, children }: {
  link: Link;
  row: ListRow | undefined;
  figure?: string;
  depth?: number;
  hideDetail?: boolean;
  /** Leads the label (a category dot). */
  children?: ReactNode;
}) {
  const select = useList((s) => s.select);
  return (
    <button
      type="button"
      className="link-row"
      style={indentStyle(depth)}
      disabled={!row}
      onClick={() => {
        if (!row) return;
        // From the Sessions page a link opens the item among all items, since that list pane holds sessions.
        if (useList.getState().sidebar.kind === "sessionPreview") useList.getState().selectSidebar({ kind: "all" });
        select(row);
      }}
    >
      {children}
      <span className="link-row__label">{link.label}</span>
      {!hideDetail && link.detail && <span className="link-row__detail">{link.detail}</span>}
      {figure !== undefined && <span className="link-row__figure">{figure}</span>}
    </button>
  );
}
