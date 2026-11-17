import type { DetailCost, ItemDetail } from "../api";
import { GlyphIcon } from "../lib/icons";

/** What the item costs: every session and when used, or that it never reaches the context. */
function costText(cost: DetailCost): string {
  const parts = [
    cost.everySession && `Every session ${cost.everySession}`,
    cost.whenUsed && `When used ${cost.whenUsed}`,
  ].filter(Boolean);
  return parts.length > 0 ? parts.join(" · ") : "Not loaded into context";
}

/** The item's kind and source, title, slug, lead paragraph, cost and notes. */
export function DetailHeader({ detail }: { detail: ItemDetail }) {
  const kind = [detail.kindLabel, detail.sourceLabel, detail.readOnly && "Read-only"].filter(Boolean).join(" · ");
  return (
    <header className="detail-head">
      <div className="detail-head__kind">
        <GlyphIcon icon={detail.icon} size={14} />
        <span>{kind}</span>
      </div>
      <h2 className="detail-head__title" title={detail.title}>
        {detail.title}
      </h2>
      {detail.slug && <p className="detail-head__slug">{detail.slug}</p>}
      {detail.lead && <p className="detail-head__lead">{detail.lead}</p>}
      {detail.cost && (
        <p className={`detail-head__cost${detail.cost.counted ? "" : " detail-head__cost--dimmed"}`}>{costText(detail.cost)}</p>
      )}
      {detail.notice && (
        <p className="detail-note detail-note--notice" role="note">
          {detail.notice}
        </p>
      )}
      {detail.stateNote && (
        <p className="detail-note" role="note">
          {detail.stateNote}
        </p>
      )}
    </header>
  );
}
