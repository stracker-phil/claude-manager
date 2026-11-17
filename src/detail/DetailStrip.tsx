import { CodeXml, FolderSearch, ListTree } from "lucide-react";
import { useEffect, useRef } from "react";
import type { ItemDetail, ListView } from "../api";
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

/** The detail pane's strip: Outline, Show Source and Reveal in Finder for the shown row. Each keeps its slot and
 *  only turns off when it doesn't apply (docs/ux.md → Stable controls). */
export function DetailStrip({ view }: { view: ListView | undefined }) {
  const row = useShownRow(view);
  const { data: detail } = useItemDetail(row?.id ?? null);
  const showSource = useDetail((s) => s.showSource);
  const toggleSource = useDetail((s) => s.toggleSource);
  const outlineButton = useRef<HTMLButtonElement>(null);
  const current = row && detail?.id === row.id ? detail : undefined;
  useOutlineRequests(outlineButton, current);
  if (!row) return null;
  const outline = current?.outline ?? [];

  return (
    <div className="detail-strip">
      <button
        type="button"
        ref={outlineButton}
        className="icon-btn detail-strip__btn"
        aria-label="Outline"
        title="Outline"
        disabled={outline.length === 0}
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
        disabled={!current?.source}
        onClick={toggleSource}
      >
        <CodeXml size={15} aria-hidden />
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
