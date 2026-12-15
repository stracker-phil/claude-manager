import { CircleCheck, TriangleAlert } from "lucide-react";
import type { DetailFacts, ItemDetail, WinnerLink } from "../api";
import { runPageCommand, runVia } from "@burrow/ui";
import { ISSUE_PLACE } from "../issues/places";
import { goToItem } from "../navigation/travel";
import { KindLine } from "./KindLine";

/** "67 every session · 687 in its own context · ✓ No issues"; the issues' messages in the count's tooltip, a click
 *  on it goes to the next issue. */
function FactRow({ facts, issues }: { facts: DetailFacts; issues: string[] }) {
  const tone = facts.tone ?? "fine";
  const className = `detail-facts__issues detail-facts__issues--${tone}`;
  const content = (
    <>
      {facts.tone ? <TriangleAlert size={12} aria-hidden /> : <CircleCheck size={12} aria-hidden />}
      {facts.issues}
    </>
  );
  return (
    <p className={`detail-facts${facts.counted ? "" : " detail-facts--dimmed"}`}>
      {facts.costs.map((cost) => (
        <span key={cost} className="detail-facts__cost">
          {cost}
        </span>
      ))}
      {issues.length > 0 ? (
        <button type="button" className={className} data-issue-field={ISSUE_PLACE.facts} title={issues.join("\n")} onClick={() => runVia("button", () => runPageCommand("item.nextIssue"))}>
          {content}
        </button>
      ) : (
        <span className={className} data-issue-field={ISSUE_PLACE.facts}>
          {content}
        </span>
      )}
    </p>
  );
}

/** A shadowed item's note, the winner a link that selects it. */
function WinnerNote({ winner }: { winner: WinnerLink }) {
  return (
    <p className="detail-note" role="note">
      {winner.before}
      <button type="button" className="link-btn detail-note__link" onClick={() => goToItem(winner.target)}>
        {winner.label}
      </button>
      {winner.after}
    </p>
  );
}

/** An item's header: kind, title, facts and notes. */
export function DetailHeader({ detail }: { detail: ItemDetail }) {
  const kind = [detail.kindLabel, detail.sourceLabel, detail.readOnly && "Read-only"].filter(Boolean).join(" · ");
  return (
    <header className="detail-head">
      <KindLine icon={detail.icon} kind={kind} shortPath={detail.shortPath} path={detail.path} />
      <h2 className="detail-head__title" title={detail.title} data-issue-field={ISSUE_PLACE.name}>
        {detail.title}
      </h2>
      {detail.slug && <p className="detail-head__slug">{detail.slug}</p>}
      {detail.lead && (
        <p className="detail-head__lead" data-issue-field={ISSUE_PLACE.description}>
          {detail.lead}
        </p>
      )}
      {detail.facts && <FactRow facts={detail.facts} issues={detail.issues.map((issue) => issue.message)} />}
      {detail.loadReason && <p className="detail-head__reason">{detail.loadReason}</p>}
      {detail.notice && (
        <p className="detail-note detail-note--notice" role="note">
          {detail.notice}
        </p>
      )}
      {detail.winner ? (
        <WinnerNote winner={detail.winner} />
      ) : (
        detail.stateNote && (
          <p className="detail-note" role="note">
            {detail.stateNote}
          </p>
        )
      )}
    </header>
  );
}
