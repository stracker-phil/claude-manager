import { useState } from "react";
import { CircleHelp } from "lucide-react";
import type { Category, Overview } from "../api";
import { CategoryDot, isFaded } from "../lib/categories";
import { useList } from "../list/state";
import { tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";
import { useOverview } from "../queries/useOverview";
import { Donut } from "./Donut";
import { WindowBars } from "./WindowBars";

/** The sidebar's context panel: what a new session starts with (docs/ux.md → Context panel). */
export function CostSummary() {
  const { data: overview } = useOverview();
  if (!overview || overview.donut.length === 0) return null;
  return <Summary overview={overview} />;
}

function Summary({ overview }: { overview: Overview }) {
  const [hovered, setHovered] = useState<Category | null>(null);
  const highlight = useList((s) => s.highlight);
  const toggleHighlight = useList((s) => s.toggleHighlight);
  const selectSidebar = useList((s) => s.selectSidebar);
  const define = useGlossary();
  const focus = hovered ?? highlight;
  const { panel } = overview;
  return (
    <div className="cost-summary" aria-label="Context usage" role="group">
      <div className="cost-summary__chart">
        <Donut
          segments={overview.donut}
          panel={panel}
          focus={focus}
          onHover={setHovered}
          onToggle={toggleHighlight}
          onOpenPreview={() => selectSidebar({ kind: "sessionPreview" })}
        />
        <span className="cost-summary__help" title={define("context-used")} tabIndex={0}>
          <CircleHelp size={13} aria-hidden />
        </span>
      </div>
      <ul className="cost-legend" onMouseLeave={() => setHovered(null)}>
        {overview.donut.map((segment) => (
          <li key={segment.category}>
            <button
              type="button"
              className={`cost-legend__row${isFaded(segment.category, focus) ? " cost-legend__row--faded" : ""}${hovered === segment.category ? " cost-legend__row--hovered" : ""}`}
              aria-pressed={highlight === segment.category}
              title={tooltip(
                segment.category === "core" ? define("core") : null,
                `${segment.percent} of every session. Click to highlight its items in the list.`,
              )}
              onMouseEnter={() => setHovered(segment.category)}
              onClick={() => toggleHighlight(segment.category)}
            >
              <CategoryDot category={segment.category} />
              <span className="cost-legend__label">{segment.label}</span>
              <span className="cost-legend__amount">{segment.amount}</span>
            </button>
          </li>
        ))}
      </ul>
      <WindowBars bars={panel.bars} focus={focus} explanation={define("context-window")} />
      <div className="cost-summary__model" title={define("model")}>
        {panel.modelLine}
      </div>
    </div>
  );
}
