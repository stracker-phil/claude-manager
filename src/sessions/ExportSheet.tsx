import { useId, useState, type ReactNode } from "react";
import { api, toAppError, type DetailLevel, type ExportFormat, type ExportPreview, type ExportRequest, type Redaction, type TurnBlock } from "../api";
import { Modal } from "../components/Modal";
import { useSessionExport } from "../queries/useSessions";
import { useStore } from "../state/store";
import { useSessions } from "./state";

const FORMATS: { value: ExportFormat; label: string }[] = [
  { value: "markdown", label: "Markdown" },
  { value: "html", label: "HTML" },
  { value: "svg", label: "SVG" },
  { value: "png", label: "PNG" },
];

const LEVELS: { value: DetailLevel; label: string }[] = [
  { value: "story", label: "Story" },
  { value: "steps", label: "Steps" },
  { value: "full", label: "Full" },
];

const REDACTIONS: { key: keyof Redaction; label: string }[] = [
  { key: "home", label: "Home folder as ~" },
  { key: "secrets", label: "Email addresses and tokens" },
  { key: "results", label: "Tool results" },
];

/** `3 · Fix the flaky sync test`, or the compaction it is. */
function blockLabel(block: TurnBlock, index: number): string {
  const text =
    block.kind === "compaction"
      ? `Compacted${block.amount ? ` at ${block.amount}` : ""}`
      : (block.prompt ?? "Continued").split("\n")[0];
  return `${index + 1} · ${text}`;
}

/** Export form for one past session, with a preview of exactly what is saved. */
export function ExportSheet({ id, turns, onClose }: { id: string; turns: TurnBlock[]; onClose: () => void }) {
  const titleId = useId();
  const readerLevel = useSessions((s) => s.level);
  const [request, setRequest] = useState<ExportRequest>(() => ({
    id,
    format: "markdown",
    level: readerLevel,
    first: 0,
    last: Math.max(turns.length - 1, 0),
    hidden: [],
    redaction: { home: true, secrets: true, results: true },
  }));
  // While the next preview loads the last one stays on screen, but it isn't what the form asks for any more.
  const { data: preview, isPlaceholderData: outdated } = useSessionExport(request);
  const change = (part: Partial<ExportRequest>) => setRequest((was) => ({ ...was, ...part }));

  const copy = () => {
    if (!preview) return;
    navigator.clipboard.writeText(preview.text).then(
      () => useStore.getState().toast("success", "Copied the Markdown"),
      () => useStore.getState().toast("error", "Could not copy the Markdown"),
    );
  };
  const save = () =>
    api.saveSessionExport(request).then(
      (path) => {
        if (path === null) return;
        useStore.getState().toast("success", `Exported to ${path}`);
        onClose();
      },
      (e: unknown) => useStore.getState().toast("error", `Could not export the session: ${toAppError(e).message}`),
    );

  return (
    <Modal onClose={onClose} labelledBy={titleId} className="export-sheet">
      <div className="export-sheet__head">
        <h2 id={titleId}>Export Session</h2>
      </div>
      <div className="export-sheet__body">
        <div className="export-sheet__controls scroller">
          <Field label="Format">
            <Segmented
              label="Format"
              options={FORMATS}
              value={request.format}
              onChange={(format) => change({ format })}
            />
          </Field>
          <Field label="Detail">
            <Segmented
              label="Detail"
              options={LEVELS}
              value={request.level}
              onChange={(level) => change({ level })}
            />
          </Field>
          <Field label="Turns">
            <TurnPicker turns={turns} first={request.first} last={request.last} hidden={request.hidden} onChange={change} />
          </Field>
          <Field label="Leave out">
            {REDACTIONS.map((option) => (
              <label key={option.key} className="export-sheet__check">
                <input
                  type="checkbox"
                  checked={request.redaction[option.key]}
                  onChange={() =>
                    change({ redaction: { ...request.redaction, [option.key]: !request.redaction[option.key] } })
                  }
                />
                <span>{option.label}</span>
              </label>
            ))}
          </Field>
        </div>
        <div className="export-sheet__preview scroller" aria-label="Preview">
          {preview && <Preview preview={preview} format={request.format} />}
        </div>
      </div>
      <div className="export-sheet__foot">
        <span className="export-sheet__file">{preview?.fileName}</span>
        <button type="button" className="btn" onClick={onClose}>Cancel</button>
        {/* Kept in its slot for every format so Save never moves. */}
        <button
          type="button"
          className="btn"
          onClick={copy}
          disabled={request.format !== "markdown" || !preview || outdated}
          title="Copy the Markdown"
        >
          Copy
        </button>
        <button type="button" className="btn btn--primary" onClick={() => void save()} disabled={!preview || preview.refused || outdated}>
          Save…
        </button>
      </div>
    </Modal>
  );
}

type Range = Pick<ExportRequest, "first" | "last" | "hidden">;

/** First and last turn (each pulls the other along so the range never turns around), then a checkbox per turn in
 *  the range. */
function TurnPicker({ turns, first, last, hidden, onChange }: Range & {
  turns: TurnBlock[];
  onChange: (range: Partial<Range>) => void;
}) {
  const labels = turns.map(blockLabel);
  const options = labels.map((label, index) => (
    <option key={index} value={index}>{label}</option>
  ));
  const toggle = (index: number) =>
    onChange({ hidden: hidden.includes(index) ? hidden.filter((was) => was !== index) : [...hidden, index] });
  return (
    <>
      <div className="export-sheet__range">
        <select
          aria-label="First turn"
          value={first}
          onChange={(e) => {
            const chosen = Number(e.target.value);
            onChange({ first: chosen, last: Math.max(chosen, last) });
          }}
        >
          {options}
        </select>
        <span aria-hidden>to</span>
        <select
          aria-label="Last turn"
          value={last}
          onChange={(e) => {
            const chosen = Number(e.target.value);
            onChange({ last: chosen, first: Math.min(first, chosen) });
          }}
        >
          {options}
        </select>
      </div>
      <ul className="export-sheet__turns scroller" aria-label="Turns to include">
        {labels.slice(first, last + 1).map((label, offset) => {
          const index = first + offset;
          return (
            <li key={index}>
              <label className="export-sheet__check" title={label}>
                <input type="checkbox" checked={!hidden.includes(index)} onChange={() => toggle(index)} />
                <span>{label}</span>
              </label>
            </li>
          );
        })}
      </ul>
    </>
  );
}

/** The Markdown as text; the other formats as the console card they look like. */
function Preview({ preview, format }: { preview: ExportPreview; format: ExportFormat }) {
  return (
    <>
      {preview.note && <p className="export-sheet__note">{preview.note}</p>}
      {format === "markdown" ? (
        <pre className="export-sheet__text">{preview.text}</pre>
      ) : (
        preview.card && (
          <img
            className="export-sheet__card"
            alt="Preview of the exported session"
            src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(preview.card)}`}
          />
        )
      )}
    </>
  );
}

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="export-sheet__field">
      <span className="export-sheet__label">{label}</span>
      {children}
    </div>
  );
}

function Segmented<T extends string>({ label, options, value, onChange }: {
  label: string;
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div className="segmented" role="group" aria-label={label}>
      {options.map((option) => (
        <button
          key={option.value}
          type="button"
          className="segmented__option"
          aria-pressed={value === option.value}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
