import type { PreviewSegment } from "../api";
import { LinkRow, type RowOf } from "../overview/links";

/** Renders a block's session text from Rust segments; imported files nest in place. */
export function BlockText({ content, rowOf }: { content: PreviewSegment[]; rowOf: RowOf }) {
  return (
    <div className="preview-text">
      {content.map((segment, index) => (
        <Segment key={index} segment={segment} rowOf={rowOf} />
      ))}
    </div>
  );
}

function Segment({ segment, rowOf }: { segment: PreviewSegment; rowOf: RowOf }) {
  switch (segment.kind) {
    case "text":
      return <span>{segment.text}</span>;
    case "dynamic":
      return (
        <span className={segment.command ? "preview-dynamic preview-dynamic--command" : "preview-dynamic"} title={segment.hint}>
          {segment.text}
        </span>
      );
    case "imported":
      return (
        <div className="preview-import" aria-label={`Imported ${segment.reference}`}>
          <div className="preview-import__head" title={segment.path}>
            <LinkRow link={segment.link} row={rowOf(segment.link)} figure={segment.amount} />
          </div>
          <BlockText content={segment.content} rowOf={rowOf} />
        </div>
      );
  }
}
