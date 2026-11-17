import { CircleAlert, CircleCheck, Info } from "lucide-react";
import type { Insight, InsightTone } from "../api";
import { LinkRow, linkKey, type RowOf } from "./links";

const TONE_ICON: Record<InsightTone, typeof Info> = { attention: CircleAlert, info: Info, fine: CircleCheck };

/** "Worth a look": each insight with the rows it is about; a click on one selects it in the list. */
export function InsightList({ insights, rowOf }: { insights: Insight[]; rowOf: RowOf }) {
  return (
    <section className="detail-section" aria-label="Worth a look">
      <h3 className="detail-section__title">Worth a look</h3>
      {insights.length === 0 ? (
        <p className="overview-quiet">Nothing stands out.</p>
      ) : (
        <ul className="insights">
          {insights.map((insight) => {
            const Icon = TONE_ICON[insight.tone];
            return (
              <li key={insight.key} className={`insight insight--${insight.tone}`}>
                <Icon className="insight__icon" size={15} aria-hidden />
                <div className="insight__body">
                  <p className="insight__text">{insight.text}</p>
                  {insight.links.length > 0 && (
                    <div className="insight__links">
                      {insight.links.map((link) => (
                        <LinkRow key={linkKey(link)} link={link} row={rowOf(link)} />
                      ))}
                    </div>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
