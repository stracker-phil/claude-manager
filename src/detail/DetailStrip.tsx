import { CodeXml, FolderSearch, History, ListTree, Pencil } from "lucide-react";
import { useEffect, useRef } from "react";
import type { ItemDetail, ListRow, ListView } from "../api";
import { cancelEditing, reviewDraft, startEditing } from "../editing/actions";
import { isEditing, useEditor } from "../editing/state";
import { hasHistory, openHistory } from "../history/actions";
import { useItemDetail } from "../queries/useItemDetail";
import { openOutline, revealInFinder } from "./actions";
import { useDetail } from "./state";
import { useShownRow } from "./useShownRow";

/** Opens the Outline under `button` when the Item menu asks for it; requests from before mounting are old. */
function useOutlineRequests(button: React.RefObject<HTMLButtonElement | null>, detail: ItemDetail | undefined) {
  const request = useDetail((s) => s.outlineRequest);
  const handled = useRef(request);
  useEffect(() => {
    if (request === handled.current) return;
    handled.current = request;
    if (button.current && detail && detail.outline.length > 0) openOutline(button.current, detail);
  }, [request, button, detail]);
}

/** Edit while reading, Cancel · Save while editing; the slot keeps its width either way. A row that can't be edited
 *  turns Edit off and says why in its tooltip. */
function EditSlot({ row, detail, editing }: { row: ListRow; detail: ItemDetail | undefined; editing: boolean }) {
  const busy = useEditor((s) => s.busy);
  if (editing) {
    return (
      <div className="detail-strip__edit">
        <button type="button" className="btn detail-strip__text-btn" onClick={() => void cancelEditing()}>
          Cancel
        </button>
        <button type="button" className="btn btn-primary detail-strip__text-btn" disabled={busy} onClick={() => void reviewDraft()}>
          Save
        </button>
      </div>
    );
  }
  const blocked = detail?.editBlocked;
  return (
    <div className="detail-strip__edit">
      <span className="detail-strip__tip" title={blocked ? `Edit: ${blocked}` : "Edit"}>
        <button type="button" className="icon-btn detail-strip__btn" aria-label="Edit" disabled={!detail || !!blocked} onClick={() => void startEditing(row.id)}>
          <Pencil size={15} aria-hidden />
        </button>
      </span>
    </div>
  );
}

/** The detail pane's actions for the shown row; each keeps its slot and only turns off when it doesn't apply
 *  (docs/ux.md → Stable controls). */
export function DetailStrip({ view }: { view: ListView | undefined }) {
  const row = useShownRow(view);
  const { data: detail } = useItemDetail(row?.id ?? null);
  const showSource = useDetail((s) => s.showSource);
  const toggleSource = useDetail((s) => s.toggleSource);
  const outlineButton = useRef<HTMLButtonElement>(null);
  const current = row && detail?.id === row.id ? detail : undefined;
  const editing = useEditor((s) => isEditing(s, row?.id));
  useOutlineRequests(outlineButton, current);
  if (!row) return null;
  const outline = current?.outline ?? [];

  return (
    <div className="detail-strip">
      <EditSlot row={row} detail={current} editing={editing} />
      <button
        type="button"
        ref={outlineButton}
        className="icon-btn detail-strip__btn"
        aria-label="Outline"
        title="Outline"
        disabled={outline.length === 0 || editing}
        onClick={(e) => current && openOutline(e.currentTarget, current)}
      >
        <ListTree size={15} aria-hidden />
      </button>
      <button
        type="button"
        className="icon-btn detail-strip__btn"
        aria-label="Show Source"
        title="Show Source"
        aria-pressed={showSource}
        disabled={!current?.source || editing}
        onClick={toggleSource}
      >
        <CodeXml size={15} aria-hidden />
      </button>
      <button
        type="button"
        className="icon-btn detail-strip__btn"
        aria-label="Show History"
        title="Show History"
        disabled={!hasHistory(row) || editing}
        onClick={() => openHistory(row)}
      >
        <History size={15} aria-hidden />
      </button>
      <button
        type="button"
        className="icon-btn detail-strip__btn"
        aria-label="Reveal in Finder"
        title="Reveal in Finder"
        disabled={!row.path}
        onClick={() => revealInFinder(row)}
      >
        <FolderSearch size={15} aria-hidden />
      </button>
    </div>
  );
}
