import { useEffect, useRef } from "react";
import type { BodyCaption, ImportEntry, ItemDetail, ListRow } from "../api";
import { DetailHeader } from "./DetailHeader";
import { headingElementId } from "./folding";
import { ImportList } from "./ImportList";
import { MarkdownView } from "./MarkdownView";
import { PropertyTable } from "./PropertyTable";
import { SkillFiles } from "./SkillFiles";
import { ISSUE_PLACE } from "../issues/places";
import { usePublishIssues, useRevealInReading } from "../issues/reveal";
import { useDetail } from "./state";

/** Scrolls to the heading the Outline asked for. */
function useScrollRequests(article: React.RefObject<HTMLElement | null>) {
  const request = useDetail((s) => s.scrollRequest);
  useEffect(() => {
    if (!request) return;
    const heading = article.current?.querySelector(`#${CSS.escape(headingElementId(request.id))}`);
    heading?.scrollIntoView?.({ block: "start" });
  }, [request, article]);
}

/** "INSTRUCTIONS … 687 tokens" above the body. */
function BodyCaptionView({ caption }: { caption: BodyCaption }) {
  return (
    <div className="detail-caption" data-issue-field={ISSUE_PLACE.body}>
      <span className="detail-caption__label">{caption.label}</span>
      <span className="detail-caption__tokens">{caption.tokens}</span>
    </div>
  );
}

/** An item's or file's detail, or its raw source while Show Source is on. */
export function ItemDetailView({ detail, importRow, onSelectRow }: {
  detail: ItemDetail;
  /** The list's row of an import, when the list shows one. */
  importRow: (entry: ImportEntry) => ListRow | undefined;
  onSelectRow: (row: ListRow) => void;
}) {
  const showSource = useDetail((s) => s.showSource);
  const article = useRef<HTMLElement>(null);
  useScrollRequests(article);
  usePublishIssues(detail.id, detail.issues);
  useRevealInReading(article);
  const source = showSource ? detail.source : null;
  return (
    <article ref={article} className="detail" aria-label={detail.title}>
      <DetailHeader detail={detail} />
      {detail.properties.length > 0 && <PropertyTable rows={detail.properties} label="Properties" />}
      {source ? (
        <pre className="md-code detail-source scroller--x" aria-label="Source" data-language={source.language ?? undefined}>
          <code>{source.text}</code>
        </pre>
      ) : (
        <>
          {detail.groups.map((group) => (
            <section key={group.title} className="detail-section" aria-label={group.title}>
              <h3 className="detail-section__title">{group.title}</h3>
              <PropertyTable rows={group.rows} label={group.title} />
            </section>
          ))}
          {detail.body.length > 0 && (
            <section className="detail-body" aria-label={detail.bodyCaption?.label ?? "Content"}>
              {detail.bodyCaption && <BodyCaptionView caption={detail.bodyCaption} />}
              <MarkdownView row={detail.id} blocks={detail.body} />
            </section>
          )}
        </>
      )}
      {(detail.files.length > 0 || detail.newFileRow) && <SkillFiles files={detail.files} newFileRow={detail.newFileRow} />}
      {detail.imports.length > 0 && <ImportList imports={detail.imports} rowOf={importRow} onSelect={onSelectRow} />}
    </article>
  );
}
