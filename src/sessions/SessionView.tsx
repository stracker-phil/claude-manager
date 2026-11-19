import { useState } from "react";
import { ChevronRight, Play, Share } from "lucide-react";
import { api, type DetailLevel, type SessionDetail, type Turn } from "../api";
import { DetailHead } from "../detail/DetailHead";
import { CategoryDot } from "../lib/categories";
import { useSessionDetail } from "../queries/useSessions";
import { attempt } from "../state/attempt";
import { ExportSheet } from "./ExportSheet";
import { useSessions } from "./state";

/** A past session: its facts, what it started with (measured from its log) and the conversation as turns. */
export function SessionView({ id }: { id: string }) {
  const { data: detail } = useSessionDetail(id);
  const [exporting, setExporting] = useState(false);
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
        <button
          type="button"
          className="btn"
          onClick={() => setExporting(true)}
          disabled={detail.turns.length === 0}
          title="Share this session as Markdown, HTML, SVG or PNG"
        >
          <Share size={13} aria-hidden /> Export…
        </button>
      </div>
      {exporting && <ExportSheet id={detail.id} turns={detail.turns} onClose={() => setExporting(false)} />}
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
          <LevelSwitch />
        </div>
        {detail.leftOut && <p className="session-view__note">{detail.leftOut}</p>}
        <ol className="transcript">
          {detail.turns.map((block, index) =>
            block.kind === "turn" ? (
              <TurnView key={index} turn={block} />
            ) : (
              <li key={index} className="transcript__compaction" role="separator">
                {block.amount ? `Compacted at ${block.amount}` : "Compacted"}
              </li>
            ),
          )}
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

const LEVELS: { level: DetailLevel; label: string; hint: string }[] = [
  { level: "story", label: "Story", hint: "Your prompts and Claude's answers, with one line for the work in between" },
  { level: "steps", label: "Steps", hint: "Adds Claude's in-between text and one line per tool call" },
  { level: "full", label: "Full", hint: "Adds what each tool call returned" },
];

function LevelSwitch() {
  const level = useSessions((s) => s.level);
  const setLevel = useSessions((s) => s.setLevel);
  return (
    <div className="segmented session-view__levels" role="group" aria-label="Detail">
      {LEVELS.map((option) => (
        <button
          key={option.level}
          type="button"
          className="segmented__option"
          aria-pressed={level === option.level}
          title={option.hint}
          onClick={() => setLevel(option.level)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** In Story, the activity line folds this turn's steps. */
function TurnView({ turn }: { turn: Turn }) {
  const level = useSessions((s) => s.level);
  const [unfolded, setUnfolded] = useState(false);
  const foldable = level === "story" && turn.steps.length > 0;
  const showSteps = level !== "story" || unfolded;
  return (
    <>
      {turn.prompt !== null && <li className="transcript__prompt">{turn.prompt}</li>}
      {turn.activity &&
        (foldable ? (
          <li>
            <button
              type="button"
              className="transcript__activity transcript__activity--toggle"
              aria-expanded={unfolded}
              onClick={() => setUnfolded((was) => !was)}
            >
              <ChevronRight size={12} aria-hidden className={unfolded ? "transcript__chevron--open" : undefined} />
              {turn.activity}
            </button>
          </li>
        ) : (
          <li className="transcript__activity">{turn.activity}</li>
        ))}
      {showSteps &&
        turn.steps.map((step, index) =>
          step.kind === "answer" ? (
            <li key={index} className="transcript__aside">{step.text}</li>
          ) : step.kind === "tool" ? (
            <ToolEntry key={index} name={step.name} summary={step.summary} result={level === "full" ? step.result : null} />
          ) : null,
        )}
      {turn.answer !== null && <li className="transcript__answer">{turn.answer}</li>}
    </>
  );
}

/** `result` is `null` below the Full level. */
function ToolEntry({ name, summary, result }: { name: string; summary: string; result: string | null }) {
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
