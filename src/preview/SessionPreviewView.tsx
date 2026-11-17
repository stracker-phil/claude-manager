import type { ListView, PreviewBlock, PreviewLayer, SessionPreview } from "../api";
import { CategoryDot } from "../lib/categories";
import { GlyphIcon } from "../lib/icons";
import { DetailHead } from "../detail/DetailHead";
import { LinkRow, linkKey, useLinkRow, type RowOf } from "../overview/links";
import { useSessionPreview } from "../queries/useOverview";
import { usePreview } from "./state";

/** The blocks a new session starts with, and switches that preview it without a source. */
export function SessionPreviewView({ view }: { view: ListView | undefined }) {
  const off = usePreview((s) => s.off);
  const { data: preview } = useSessionPreview(off);
  const rowOf = useLinkRow(view);
  if (!preview) return null;
  return (
    <article className="detail session-preview" aria-label="Session Preview">
      <PreviewHead preview={preview} />
      <Layers layers={preview.layers} />
      <ol className="preview-blocks" aria-label="Blocks">
        {preview.blocks.map((block) => (
          <Block key={block.key} block={block} rowOf={rowOf} />
        ))}
      </ol>
    </article>
  );
}

function PreviewHead({ preview }: { preview: SessionPreview }) {
  const shares = preview.windows.map((window) => `${window.percent} of ${window.label}`).join(" · ");
  return (
    <DetailHead
      kind="Session Preview"
      title={`${preview.total} tokens`}
      titleClassName={preview.warning ? "preview-total--warning" : undefined}
    >
      <p className="detail-head__cost">
        {shares}
        {preview.delta && <span className="preview-delta"> · {preview.delta} with sources off</span>}
      </p>
      <p className="detail-head__lead">
        What a new session starts with, in order. Switch a source off to see the session without it; nothing is
        changed on disk.
      </p>
    </DetailHead>
  );
}

/** One switch per source; state by color, so a switch keeps its size. Turn All On keeps its slot. */
function Layers({ layers }: { layers: PreviewLayer[] }) {
  const toggleLayer = usePreview((s) => s.toggleLayer);
  const turnAllOn = usePreview((s) => s.turnAllOn);
  const anyOff = layers.some((layer) => !layer.on);
  return (
    <section className="detail-section" aria-label="Sources">
      <div className="preview-layers__head">
        <h3 className="detail-section__title">Sources</h3>
        <button
          type="button"
          className="link-btn preview-layers__all"
          style={{ visibility: anyOff ? "visible" : "hidden" }}
          aria-hidden={!anyOff}
          tabIndex={anyOff ? 0 : -1}
          onClick={turnAllOn}
        >
          Turn All On
        </button>
      </div>
      <div className="preview-layers" role="group" aria-label="Sources in the preview">
        {layers.map((layer) => (
          <button
            key={layer.key}
            type="button"
            className="layer-chip"
            aria-pressed={layer.on}
            title={layer.on ? `Preview the session without ${layer.label}` : `Put ${layer.label} back into the preview`}
            onClick={() => toggleLayer(layer.key)}
          >
            <GlyphIcon icon={layer.icon} size={13} />
            <span className="layer-chip__label">{layer.label}</span>
            <span className="layer-chip__amount">{layer.amount}</span>
          </button>
        ))}
      </div>
    </section>
  );
}

function Block({ block, rowOf }: { block: PreviewBlock; rowOf: RowOf }) {
  return (
    <li className="preview-block">
      <div className="preview-block__head">
        {block.link ? (
          <div className="preview-block__name">
            <LinkRow link={block.link} row={rowOf(block.link)} hideDetail>
              <CategoryDot category={block.category} />
            </LinkRow>
          </div>
        ) : (
          <span className="preview-block__name">
            <CategoryDot category={block.category} />
            <span className="link-row__label">{block.title}</span>
          </span>
        )}
        <span className="preview-block__amount">{block.amount}</span>
      </div>
      <p className="preview-block__subtitle" title={block.subtitle}>
        {block.subtitle}
      </p>
      {block.lines.length > 0 && (
        <div className="preview-block__lines">
          {block.lines.map((line) => (
            <LinkRow
              key={linkKey(line.link)}
              link={line.link}
              row={rowOf(line.link)}
              figure={line.amount}
              depth={line.depth}
            />
          ))}
        </div>
      )}
    </li>
  );
}
