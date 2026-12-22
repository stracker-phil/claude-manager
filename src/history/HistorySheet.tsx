import { useId } from "react";
import { toAppError, type HistoryEntry } from "../api";
import { EmptyState, InlineAlert, Modal } from "@burrow/ui";
import { useFileHistory } from "../queries/useHistory";
import { closeHistory, reviewRevert, showChanges } from "./actions";
import type { HistoryFile } from "./state";

function othersText(n: number): string {
  if (n === 0) return "";
  return n === 1 ? " · and 1 other file" : ` · and ${n} other files`;
}

/** The time, what the change did to this file, and how many other files it touched. */
function entryMeta(entry: HistoryEntry): string {
  return `${entry.when} · ${entry.change}${othersText(entry.others)}`;
}

function EntryRow({ entry, busy }: { entry: HistoryEntry; busy: boolean }) {
  return (
    <li className="history-row">
      <div className="history-row__text">
        <span className="history-row__summary">{entry.summary}</span>
        <span className="history-row__meta">{entryMeta(entry)}</span>
      </div>
      <button type="button" className="btn" disabled={busy} onClick={() => void showChanges(entry)}>
        Show Changes
      </button>
      <button type="button" className="btn" disabled={busy} onClick={() => void reviewRevert(entry)}>
        Revert…
      </button>
    </li>
  );
}

/** A file's history: each change applied in Claude Manager, newest first, with Show Changes and Revert…. */
export function HistorySheet({ file, busy }: { file: HistoryFile; busy: boolean }) {
  const titleId = useId();
  const { data: entries, error } = useFileHistory(file.path);
  let body: React.ReactNode = null;
  if (error) body = <InlineAlert title="Could not load the history">{toAppError(error).message}</InlineAlert>;
  else if (entries?.length === 0) body = <EmptyState title="No changes to this file were made in Claude Manager yet." />;
  else if (entries)
    body = (
      <ul className="history-list" aria-label="Changes">
        {entries.map((entry) => (
          <EntryRow key={entry.id} entry={entry} busy={busy} />
        ))}
      </ul>
    );
  return (
    <Modal onClose={closeHistory} labelledBy={titleId} className="history-sheet">
      <header className="history-sheet__head">
        <h2 id={titleId}>History</h2>
        <p className="history-sheet__file" title={file.path}>
          {file.name}
        </p>
      </header>
      <div className="history-sheet__body scroller">{body}</div>
      <div className="sheet__actions">
        <button type="button" className="btn btn--primary" onClick={closeHistory}>
          Done
        </button>
      </div>
    </Modal>
  );
}
