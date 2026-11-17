import { useEffect, useRef } from "react";
import type { ImportEntry, ItemDetail, ListRow } from "../api";
import { DetailHeader } from "./DetailHeader";
import { headingElementId } from "./folding";
import { ImportList } from "./ImportList";
import { MarkdownView } from "./MarkdownView";
import { PropertyTable } from "./PropertyTable";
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
  const source = showSource ? detail.source : null;
  return (
    <article ref={article} className="detail" aria-label={detail.title}>
      <DetailHeader detail={detail} />
      {detail.properties.length > 0 && <PropertyTable rows={detail.properties} label="Properties" />}
      {source ? (
        <pre className="md-code detail-source" aria-label="Source" data-language={source.language ?? undefined}>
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
          {detail.body.length > 0 && <MarkdownView row={detail.id} blocks={detail.body} />}
        </>
      )}
      {detail.imports.length > 0 && <ImportList imports={detail.imports} rowOf={importRow} onSelect={onSelectRow} />}
      {detail.displayPath && (
        <p className="detail-path" title={detail.path ?? undefined}>
          {detail.displayPath}
        </p>
      )}
    </article>
  );
}
