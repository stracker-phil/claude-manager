import type { Load } from "../api";

const LOADS: Load[] = ["everySession", "whenUsed"];
const LABELS: Record<Load, string> = { everySession: "Every session", whenUsed: "When used" };
const CLASSES: Record<Load, string> = { everySession: "load-dot--every-session", whenUsed: "load-dot--when-used" };

/** Files mode: ● the file reaches every session, ◌ only when used. */
export function LoadDot({ load }: { load: Load }) {
  return <span className={`load-dot ${CLASSES[load]}`} role="img" aria-label={LABELS[load]} title={LABELS[load]} />;
}

/** Files mode's footer: what the dots mean. */
export function LoadLegend() {
  return (
    <div className="load-legend" aria-label="Legend">
      {LOADS.map((load) => (
        <span key={load} className="load-legend__entry">
          <span className={`load-dot ${CLASSES[load]}`} aria-hidden />
          {LABELS[load]}
        </span>
      ))}
    </div>
  );
}
