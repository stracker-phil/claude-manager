import { useState } from "react";
import type { Category, DonutSegment, Overview } from "../api";
import { CATEGORY_COLOR, CategoryDot } from "../lib/categories";
import { useList } from "../list/state";
import { tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";
import { useOverview } from "../queries/useOverview";

const SIZE = 76;
const RADIUS = 31;
const STROKE = 10;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
/** The surface gap between two segments, in pixels along the ring. */
const GAP = 2;

/** One arc: a dash of the ring, starting at `start` of the circle (clockwise from the top). */
function Arc({ segment, faded, onHover, onClick }: {
  segment: DonutSegment;
  faded: boolean;
  onHover: (category: Category | null) => void;
  onClick: () => void;
}) {
  const gap = segment.sweep < 1 ? GAP : 0;
  const length = Math.max(segment.sweep * CIRCUMFERENCE - gap, 0.75);
  return (
    <circle
      className={`donut__arc${faded ? " donut__arc--faded" : ""}`}
      cx={SIZE / 2}
      cy={SIZE / 2}
      r={RADIUS}
      stroke={CATEGORY_COLOR[segment.category]}
      strokeWidth={STROKE}
      strokeDasharray={`${length} ${CIRCUMFERENCE - length}`}
      strokeDashoffset={-segment.start * CIRCUMFERENCE}
      transform={`rotate(-90 ${SIZE / 2} ${SIZE / 2})`}
      onMouseEnter={() => onHover(segment.category)}
      onMouseLeave={() => onHover(null)}
      onClick={onClick}
    />
  );
}

/** A donut of the every-session cost by category with its legend; a click highlights a category in the list. */
export function CostSummary() {
  const { data: overview } = useOverview();
  if (!overview || overview.donut.length === 0) return null;
  return <Summary overview={overview} />;
}

function Summary({ overview }: { overview: Overview }) {
  const [hovered, setHovered] = useState<Category | null>(null);
  const highlight = useList((s) => s.highlight);
  const toggleHighlight = useList((s) => s.toggleHighlight);
  const define = useGlossary();
  const focus = hovered ?? highlight;
  return (
    <div className="cost-summary" aria-label="Cost by category" role="group">
      <svg className="donut" width={SIZE} height={SIZE} viewBox={`0 0 ${SIZE} ${SIZE}`} aria-hidden>
        {overview.donut.map((segment) => (
          <Arc
            key={segment.category}
            segment={segment}
            faded={focus !== null && focus !== segment.category}
            onHover={setHovered}
            onClick={() => toggleHighlight(segment.category)}
          />
        ))}
        <text className="donut__total" x={SIZE / 2} y={SIZE / 2} textAnchor="middle" dominantBaseline="central">
          {overview.everySession}
        </text>
      </svg>
      <ul className="cost-legend">
        {overview.donut.map((segment) => (
          <li key={segment.category}>
            <button
              type="button"
              className={`cost-legend__row${hovered === segment.category ? " cost-legend__row--hovered" : ""}`}
              aria-pressed={highlight === segment.category}
              title={tooltip(
                segment.category === "core" ? define("core") : null,
                `${segment.percent} of every session. Click to highlight its items in the list.`,
              )}
              onMouseEnter={() => setHovered(segment.category)}
              onMouseLeave={() => setHovered(null)}
              onClick={() => toggleHighlight(segment.category)}
            >
              <CategoryDot category={segment.category} />
              <span className="cost-legend__label">{segment.label}</span>
              <span className="cost-legend__amount">{segment.amount}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
