import { EmptyState, InlineAlert } from "@burrow/ui";
import { toAppError, type ImportEntry, type ListView } from "../api";
import { findRow } from "../list/rows";
import { useList } from "../list/state";
import { OverviewView } from "../overview/OverviewView";
import { SessionPreviewView } from "../preview/SessionPreviewView";
import { SessionView } from "../sessions/SessionView";
import { useSessions } from "../sessions/state";
import { ItemEditor } from "../editing/ItemEditor";
import { useEditor } from "../editing/state";
import { useItemDetail } from "../queries/useItemDetail";
import { ItemDetailView } from "./ItemDetailView";
import { ScopeView } from "./ScopeView";
import { useShownRow } from "./useShownRow";

/** The shown row's detail, else the sidebar entry's page (overview, the preview or a past session), a group's summary
 *  (a plugin's facts) or a hint. */
export function DetailPane({ view }: { view: ListView | undefined }) {
  const row = useShownRow(view);
  const sidebar = useList((s) => s.sidebar);
  const session = useSessions((s) => s.session);
  if (row) return <ShownDetail id={row.id} view={view} />;
  if (sidebar.kind === "environment") return <OverviewView view={view} />;
  if (sidebar.kind === "sessionPreview") return session ? <SessionView key={session} id={session} /> : <SessionPreviewView view={view} />;
  if (sidebar.kind === "group" && view?.scope) return <ScopeView scope={view.scope} />;
  return <EmptyState title="No item selected" text="Select an item to see what it loads and what it costs." />;
}

function ShownDetail({ id, view }: { id: string; view: ListView | undefined }) {
  const { data: detail, error } = useItemDetail(id);
  const mode = useList((s) => s.mode);
  const select = useList((s) => s.select);
  const form = useEditor((s) => s.form);
  const draft = useEditor((s) => s.draft);
  if (form?.id === id && draft) return <ItemEditor form={form} draft={draft} detail={detail?.id === id ? detail : undefined} />;
  // An import's row in Sources and Types mode, its file's row in Files mode; sorted by cost the list has neither.
  const importRow = (entry: ImportEntry) => findRow(view, mode === "files" ? entry.fileRowId : entry.rowId);
  if (error && detail?.id !== id) {
    const { kind, message } = toAppError(error);
    if (kind === "not_found") return <EmptyState title="This is no longer in the environment." />;
    return <InlineAlert title="Could not load the item">{message}</InlineAlert>;
  }
  if (!detail) return null;
  return <ItemDetailView detail={detail} importRow={importRow} onSelectRow={select} />;
}
