import { useState } from "react";
import { ChevronRight, Play } from "lucide-react";
import { api, type SessionDetail, type TranscriptEntry } from "../api";
import { DetailHead } from "../detail/DetailHead";
import { CategoryDot } from "../lib/categories";
import { useSessionDetail } from "../queries/useSessions";
import { attempt } from "../state/attempt";

/** A past session: its facts, what it started with (measured from its log) and the conversation. */
export function SessionView({ id }: { id: string }) {
  const { data: detail } = useSessionDetail(id);
  if (!detail || detail.id !== id) return null;
  return (
    <article className="detail session-view" aria-label="Session">
      <DetailHead kind="Session" title={detail.title}>
        <p className="detail-head__cost">{detail.when}</p>
      </DetailHead>
      <div className="session-view__actions">
        <button
          type="button"
          className="btn"
          onClick={() => void attempt(api.resumeSession(detail.id), "Could not resume the session")}
          title="Continue this session in Claude Code (claude --resume)"
        >
          <Play size={13} aria-hidden /> Resume in Claude Code
        </button>
      </div>
      <table className="properties" aria-label="Facts">
        <tbody>
          {detail.facts.map((fact) => (
            <tr key={fact.label}>
              <th scope="row" className="properties__label">{fact.label}</th>
              <td className="properties__value">{fact.value}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <Start detail={detail} />
      <section className="detail-section" aria-label="Conversation">
        <div className="detail-caption">
          <span className="detail-caption__label">Conversation</span>
        </div>
        {detail.leftOut && <p className="session-view__note">{detail.leftOut}</p>}
        <ol className="transcript">
          {detail.entries.map((entry, index) => (
            <Entry key={index} entry={entry} />
          ))}
        </ol>
      </section>
    </article>
  );
}

function Start({ detail }: { detail: SessionDetail }) {
  if (detail.start.length === 0) {
    return <p className="session-view__note">The log doesn't show what this session started with.</p>;
  }
  return (
    <section className="detail-section" aria-label="Session start">
      <div className="detail-caption">
        <span className="detail-caption__label">Session start</span>
        <span className="detail-caption__tokens">{detail.startTotal}</span>
      </div>
      <ul className="session-start">
        {detail.start.map((row) => (
          <li key={row.category} className="session-start__row">
            <CategoryDot category={row.category} />
            <span className="session-start__label">{row.label}</span>
            <span className="session-start__amount">{row.amount}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Entry({ entry }: { entry: TranscriptEntry }) {
  switch (entry.kind) {
    case "prompt":
      return <li className="transcript__prompt">{entry.text}</li>;
    case "answer":
      return <li className="transcript__answer">{entry.text}</li>;
    case "tool":
      return <ToolEntry name={entry.name} summary={entry.summary} result={entry.result} />;
    case "compaction":
      return (
        <li className="transcript__compaction" role="separator">
          {entry.amount ? `Compacted at ${entry.amount}` : "Compacted"}
        </li>
      );
  }
}

function ToolEntry({ name, summary, result }: { name: string; summary: string; result: string }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="transcript__tool">
      <button
        type="button"
        className="transcript__tool-head"
        aria-expanded={open}
        disabled={!result}
        onClick={() => setOpen((was) => !was)}
      >
        <ChevronRight size={12} aria-hidden className={open ? "transcript__chevron--open" : undefined} />
        <span className="transcript__tool-name">{name}</span>
        <span className="transcript__tool-summary">{summary}</span>
      </button>
      {open && <pre className="transcript__tool-result">{result}</pre>}
    </li>
  );
}
