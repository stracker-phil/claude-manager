import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import { History, ListStart } from "lucide-react";
import { useSessionList } from "../queries/useSessions";
import { useSessions } from "./state";

/** The list pane's header on the Sessions page. */
export function SessionsStrip() {
  const { data: list } = useSessionList();
  const count = list?.rows.length ?? 0;
  return (
    <div className="list-head">
      <div className="list-head__titles">
        <span className="list-head__title">Sessions</span>
        <span className="list-head__subtitle" title={list?.kept}>
          {count === 1 ? "1 past session" : `${count} past sessions`}
        </span>
      </div>
    </div>
  );
}

/** Preview first, always there; then the open project's past sessions, newest first. ↑ and ↓ move the selection. */
export function SessionList() {
  const { data: list } = useSessionList();
  const session = useSessions((s) => s.session);
  const select = useSessions((s) => s.select);
  const rows = list?.rows ?? [];
  // A session that's no longer listed (another project, a deleted log) gives way to the preview.
  useEffect(() => {
    if (list && session !== null && !list.rows.some((row) => row.id === session)) select(null);
  }, [list, session, select]);
  const ids = [null, ...rows.map((row) => row.id)];
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    select(nextId(ids, session, e.key === "ArrowDown" ? 1 : -1));
  };
  return (
    <div className="item-list session-list" role="listbox" aria-label="Sessions" tabIndex={0} onKeyDown={onKeyDown}>
      <Row
        icon={<ListStart size={16} aria-hidden />}
        title="Preview"
        description="What a new session starts with"
        selected={session === null}
        onSelect={() => select(null)}
      />
      <div className="list-section__header">
        <span className="list-section__title">Past sessions</span>
        <span className="list-section__count">{rows.length}</span>
      </div>
      {list && rows.length === 0 && (
        <p className="empty-state session-list__empty">No session logs for this project yet.</p>
      )}
      {rows.map((row) => (
        <Row
          key={row.id}
          icon={<History size={16} aria-hidden />}
          title={row.title}
          description={[row.subtitle, row.note].filter(Boolean).join(" · ")}
          amount={row.amount}
          selected={row.id === session}
          onSelect={() => select(row.id)}
        />
      ))}
    </div>
  );
}

/** The id `step` rows away from `current` in `ids`, held at both ends. */
function nextId(ids: (string | null)[], current: string | null, step: number): string | null {
  const at = Math.min(Math.max(ids.indexOf(current) + step, 0), ids.length - 1);
  return ids[at];
}

function Row({ icon, title, description, amount, selected, onSelect }: {
  icon: ReactNode;
  title: string;
  description: string;
  amount?: string;
  selected: boolean;
  onSelect: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (selected) ref.current?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);
  return (
    <div
      ref={ref}
      role="option"
      aria-selected={selected}
      aria-label={title}
      aria-description={description || undefined}
      className={`list-row list-row--tall${selected ? " list-row--selected" : ""}`}
      title={title}
      onClick={onSelect}
    >
      <span className="list-row__chevron" aria-hidden />
      <span className="list-row__icon">{icon}</span>
      <span className="list-row__text">
        <span className="list-row__title">
          <span className="list-row__name">{title}</span>
        </span>
        <span className="list-row__description">{description}</span>
      </span>
      <span className="list-row__figures">
        {amount && <span className="list-row__figure">{amount}</span>}
      </span>
    </div>
  );
}
