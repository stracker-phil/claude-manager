import { useId } from "react";
import type { Category, ContextPanel, DonutSegment } from "../api";
import { CATEGORY_COLOR, isFaded } from "../lib/categories";

const SIZE = 112;
const STROKE = 13;
/** How far the focused segment grows outward; the ring leaves room for it, so nothing around it moves. */
const GROWTH = 3;
const RADIUS = (SIZE - STROKE) / 2 - GROWTH;
/** The surface gap between two segments, in pixels along the ring. */
const GAP = 2;
const CENTER = SIZE / 2;
/** The center button's name, kept while its value changes; the value is read from the live region. */
const OPEN_PREVIEW = "Show everything a session starts with";

/** A dash of the ring from `start` of the circle (clockwise from the top). The focused one grows outward
 *  only: its inner edge stays, its outer edge moves out. */
function Arc({ segment, focused, faded, onHover, onClick }: {
  segment: DonutSegment;
  focused: boolean;
  faded: boolean;
  onHover: (category: Category | null) => void;
  onClick: () => void;
}) {
  const radius = focused ? RADIUS + GROWTH / 2 : RADIUS;
  const circumference = 2 * Math.PI * radius;
  const gap = segment.sweep < 1 ? GAP : 0;
  const length = Math.max(segment.sweep * circumference - gap, 0.75);
  return (
    <circle
      className={`donut__arc${faded ? " donut__arc--faded" : ""}`}
      cx={CENTER}
      cy={CENTER}
      r={radius}
      stroke={CATEGORY_COLOR[segment.category]}
      strokeWidth={focused ? STROKE + GROWTH : STROKE}
      strokeDasharray={`${length} ${circumference - length}`}
      strokeDashoffset={-segment.start * circumference}
      transform={`rotate(-90 ${CENTER} ${CENTER})`}
      onMouseEnter={() => onHover(segment.category)}
      onMouseLeave={() => onHover(null)}
      onClick={onClick}
    />
  );
}

/** The donut of the every-session cost by category. Its center shows the share of the primary window, or the
 *  focused category's tokens and name, and opens the session preview. */
export function Donut({ segments, panel, focus, onHover, onToggle, onOpenPreview }: {
  segments: DonutSegment[];
  panel: ContextPanel;
  focus: Category | null;
  onHover: (category: Category | null) => void;
  onToggle: (category: Category) => void;
  onOpenPreview: () => void;
}) {
  const focused = segments.find((segment) => segment.category === focus);
  const liveId = useId();
  const value = focused ? focused.amount : panel.percent;
  const caption = focused ? focused.label : panel.caption;
  return (
    <div className="donut" style={{ width: SIZE, height: SIZE }}>
      <svg width={SIZE} height={SIZE} viewBox={`0 0 ${SIZE} ${SIZE}`} aria-hidden>
        {segments.map((segment) => (
          <Arc
            key={segment.category}
            segment={segment}
            focused={segment.category === focus}
            faded={isFaded(segment.category, focus)}
            onHover={onHover}
            onClick={() => onToggle(segment.category)}
          />
        ))}
      </svg>
      <button
        type="button"
        className="donut__center"
        title={OPEN_PREVIEW}
        aria-label={OPEN_PREVIEW}
        aria-describedby={liveId}
        onClick={onOpenPreview}
      >
        <span className="donut__value" aria-hidden>
          {value}
        </span>
        <span className="donut__caption" aria-hidden>
          {caption}
        </span>
      </button>
      <span id={liveId} className="visually-hidden" aria-live="polite">
        {`${value} ${caption}`}
      </span>
    </div>
  );
}
