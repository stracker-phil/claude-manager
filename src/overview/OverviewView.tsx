import type { ListView } from "../api";
import { DetailHead } from "../detail/DetailHead";
import { useEnvironment } from "../queries/useEnvironment";
import { useOverview } from "../queries/useOverview";
import { Breakdown } from "./Breakdown";
import { InsightList } from "./InsightList";
import { useLinkRow } from "./links";
import { WindowShares } from "./WindowShares";

/** Renders nothing until the first scan is done. */
export function OverviewView({ view }: { view: ListView | undefined }) {
  const { data: overview } = useOverview();
  const { data: environment } = useEnvironment();
  const rowOf = useLinkRow(view);
  if (!overview) return null;
  const where = [environment?.profile.displayPath, environment?.project?.displayPath].filter(Boolean).join(" · ");
  return (
    <article className="detail overview" aria-label="Environment">
      <DetailHead kind="Environment" title={environment?.project?.name ?? environment?.profile.name ?? "Environment"}>
        {where && <p className="detail-head__slug">{where}</p>}
      </DetailHead>
      <dl className="overview-stats">
        <div className={`overview-stat${overview.warning ? " overview-stat--warning" : ""}`}>
          <dt>Every session</dt>
          <dd>{overview.everySession}</dd>
        </div>
        <div className="overview-stat">
          <dt>When used</dt>
          <dd>{overview.whenUsed}</dd>
        </div>
        <div className="overview-stat">
          <dt>Model</dt>
          <dd title={overview.model}>{overview.model}</dd>
        </div>
      </dl>
      <WindowShares windows={overview.windows} warning={overview.warning} />
      <InsightList insights={overview.insights} rowOf={rowOf} />
      <Breakdown categories={overview.breakdown} rowOf={rowOf} />
    </article>
  );
}
