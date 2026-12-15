import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, type MouseEvent } from "react";
import type { ListRow, ListView } from "../api";
import { openContextMenu, runPageCommand, runVia, useListGlide, useListKeys } from "@burrow/ui";
import { rowMenu } from "../detail/actions";
import { operationEntries } from "../operations/rows";
import { useItemDetail } from "../queries/useItemDetail";
import { ListRowView } from "./ListRowView";
import { findRow, selectableRows, shownSections } from "./rows";
import { useList } from "./state";

const rowId = (row: ListRow) => row.id;
const rowName = (row: ListRow) => row.name;

function EmptyList({ view }: { view: ListView }) {
  const setSearch = useList((s) => s.setSearch);
  const toggleEverySessionOnly = useList((s) => s.toggleEverySessionOnly);
  const empty = view.empty;
  if (!empty) return null;
  return (
    <div className="empty-state list-empty">
      <p>{empty.text}</p>
      {(empty.clearSearch || empty.clearEverySession) && (
        <div className="list-empty__actions">
          {empty.clearSearch && (
            <button type="button" className="btn" onClick={() => setSearch("")}>
              Clear Search
            </button>
          )}
          {empty.clearEverySession && (
            <button type="button" className="btn" onClick={toggleEverySessionOnly}>
              Show All
            </button>
          )}
        </div>
      )}
    </div>
  );
}

/** Everything in the sidebar selection under sticky group headers, or one flat list sorted by cost (docs/ux.md
 *  → Main window). Keeps the selected row's data in the store for the detail and for mode switches. */
export function ItemList({ view }: { view: ListView | undefined }) {
  const folded = useList((s) => s.folded);
  const selected = useList((s) => s.selected);
  const select = useList((s) => s.select);
  const showSelected = useList((s) => s.showSelected);
  const toggleFolded = useList((s) => s.toggleFolded);
  const highlight = useList((s) => s.highlight);
  const mode = useList((s) => s.mode);
  const sidebarKind = useList((s) => s.sidebar.kind);
  const groupKey = useList((s) => (s.sidebar.kind === "group" ? s.sidebar.key : null));
  const list = useRef<HTMLDivElement>(null);
  const shown = useMemo(() => shownSections(view?.sections ?? [], folded), [view, folded]);
  const rows = useMemo(() => selectableRows(shown), [shown]);
  // ↵ edits the selected row as Edit (⌘E) does, only when Rust says it can be edited.
  const { data: detail } = useItemDetail(selected);
  const editable = !!detail && detail.id === selected && !detail.editBlocked;
  const edit = useCallback(() => {
    if (editable) runVia("button", () => runPageCommand("item.edit"));
  }, [editable]);
  useListKeys({ list, rows, selected, idOf: rowId, textOf: rowName, select, onEnter: edit });
  useListGlide(list);

  // A right-click selects what it opens the menu for, as Finder does; a folder only folds, so it stays unselected.
  const openRowMenu = useCallback(
    (row: ListRow, e: MouseEvent) => {
      if (row.kind !== "folder") select(row);
      openContextMenu(e, [...rowMenu(row), ...operationEntries(row)], row.name);
    },
    [select],
  );

  // Another mode or group is another list: it starts at the top, then the selected row scrolls into view.
  useLayoutEffect(() => {
    list.current?.parentElement?.scrollTo?.({ top: 0 });
  }, [mode, sidebarKind, groupKey]);

  useEffect(() => {
    const row = findRow(view, selected);
    if (row) showSelected(row);
  }, [view, selected, showSelected]);

  return (
    <div ref={list} className="item-list" role="listbox" aria-label="Items" tabIndex={0}>
      {view && <EmptyList view={view} />}
      {shown.map(({ section, rows: sectionRows }) => (
        <div key={section.key} className="list-section" role="group" aria-label={section.title ?? "Sorted by cost"}>
          {section.title && (
            <div className="list-section__header">
              <span className="list-section__title">{section.title}</span>
              <span className="list-section__count">{section.count}</span>
              {section.note && <span className="list-section__note" title={section.note}>{section.note}</span>}
            </div>
          )}
          {sectionRows.map((row) => (
            <ListRowView
              key={row.id}
              row={row}
              selected={row.id === selected}
              folded={!!folded[row.id]}
              // While the donut highlights a category, the rows of the others fade.
              faded={highlight !== null && row.category !== highlight}
              onSelect={select}
              onToggleFold={toggleFolded}
              onContextMenu={openRowMenu}
            />
          ))}
        </div>
      ))}
    </div>
  );
}
