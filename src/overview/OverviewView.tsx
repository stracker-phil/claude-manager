import type { ListView } from "../api";
import { DetailHead } from "../detail/DetailHead";
import { useEnvironment } from "../queries/useEnvironment";
import { useGlossary } from "../queries/useNavigation";
import { useOverview } from "../queries/useOverview";
import { Breakdown } from "./Breakdown";
import { CostTable } from "./CostTable";
import { InsightList } from "./InsightList";
import { useLinkRow } from "./links";
import { WindowShares } from "./WindowShares";

/** Renders nothing until the first scan is done. */
export function OverviewView({ view }: { view: ListView | undefined }) {
  const { data: overview } = useOverview();
  const { data: environment } = useEnvironment();
  const rowOf = useLinkRow(view);
  const define = useGlossary();
  if (!overview) return null;
  const name = environment?.project?.name ?? environment?.profile.name ?? "";
  const where = [environment?.profile.displayPath, environment?.project?.displayPath].filter(Boolean).join(" · ");
  return (
    <article className="detail overview" aria-label="Environment">
      <DetailHead kind={name} title="Environment">
        <p className="detail-head__lead">{overview.lead}</p>
        {where && <p className="detail-head__slug">{where}</p>}
      </DetailHead>
      <dl className="overview-stats">
        <div className={`overview-stat${overview.warning ? " overview-stat--warning" : ""}`}>
          <dt title={define("every-session")}>Every session</dt>
          <dd>{overview.everySession}</dd>
        </div>
        <div className="overview-stat">
          <dt title={define("when-used")}>When used</dt>
          <dd>{overview.whenUsed}</dd>
        </div>
        <div className="overview-stat">
          <dt>Items</dt>
          <dd>{overview.items}</dd>
        </div>
      </dl>
      <WindowShares windows={overview.windows} warning={overview.warning} />
      <InsightList insights={overview.insights} rowOf={rowOf} />
      <CostTable title="By source" rows={overview.bySource} />
      <CostTable title="By type" rows={overview.byType} />
      <Breakdown categories={overview.breakdown} rowOf={rowOf} />
      <p className="overview-footnote">{overview.footnote}</p>
    </article>
  );
}
