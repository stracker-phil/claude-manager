import { useState } from "react";
import { CircleHelp } from "lucide-react";
import type { Category, Overview } from "../api";
import { CategoryDot, isFaded } from "../lib/categories";
import { useList } from "../list/state";
import { tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";
import { useOverview } from "../queries/useOverview";
import { useSessionDetail } from "../queries/useSessions";
import { useSessions } from "../sessions/state";
import { Donut } from "./Donut";
import { WindowBars } from "./WindowBars";

/** The sidebar's context panel: what a new session starts with (docs/ux.md → Context panel). */
export function CostSummary() {
  const { data: overview } = useOverview();
  const shown = useShownSession();
  const source = shown && shown.donut.length > 0 ? shown : overview;
  if (!source || source.donut.length === 0) return null;
  return <Summary donut={source.donut} panel={source.panel} />;
}

/** The past session selected on the Sessions page, whose donut and panel stand in for the environment's. Rust
 *  builds both panels; the page only picks the one for what is selected, as it picks the detail. */
function useShownSession() {
  const onSessions = useList((s) => s.sidebar.kind === "sessionPreview");
  const session = useSessions((s) => s.session);
  const id = onSessions ? session : null;
  const { data: detail } = useSessionDetail(id);
  return id !== null && detail?.id === id ? detail : undefined;
}

function Summary({ donut, panel }: { donut: Overview["donut"]; panel: Overview["panel"] }) {
  const [hovered, setHovered] = useState<Category | null>(null);
  const highlight = useList((s) => s.highlight);
  const toggleHighlight = useList((s) => s.toggleHighlight);
  const selectSidebar = useList((s) => s.selectSidebar);
  const define = useGlossary();
  const selectSession = useSessions((s) => s.select);
  const focus = hovered ?? highlight;
  const openPreview = () => {
    selectSession(null);
    selectSidebar({ kind: "sessionPreview" });
  };
  return (
    <div className="cost-summary" aria-label="Context usage" role="group">
      <div className="cost-summary__chart">
        <Donut
          segments={donut}
          panel={panel}
          focus={focus}
          onHover={setHovered}
          onToggle={toggleHighlight}
          onOpenPreview={openPreview}
        />
        <span className="cost-summary__help" title={define("context-used")} tabIndex={0}>
          <CircleHelp size={13} aria-hidden />
        </span>
      </div>
      <ul className="cost-legend" onMouseLeave={() => setHovered(null)}>
        {donut.map((segment) => (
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
      <WindowBars bars={panel.bars} focus={focus} explanation={tooltip(define("context-window"), panel.windowNote)} />
      <div className="cost-summary__model" title={define("model")}>
        {panel.modelLine}
      </div>
    </div>
  );
}
