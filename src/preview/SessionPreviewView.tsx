import { useRef } from "react";
import { ChevronRight } from "lucide-react";
import { api, type ListView, type PreviewBlock, type PreviewLayer, type SessionPreview } from "../api";
import { CategoryDot } from "../lib/categories";
import { GlyphIcon } from "../lib/icons";
import { useHeightGlide } from "../lib/motion";
import { DetailHead } from "../detail/DetailHead";
import { LinkRow, useLinkRow, type RowOf } from "../overview/links";
import { useSessionPreview } from "../queries/useOverview";
import { attempt } from "../state/attempt";
import { BlockText } from "./BlockText";
import { usePreview } from "./state";

/** The bus commands that switch the preview; the Preview menu and the palette run the same ones. */
const INCLUDE_PREFIX = "preview:include:";
const RESET = "preview:reset";

const run = (command: string) => void attempt(api.runCommand(command), "Could not change the session preview");

/** The blocks a new session starts with, and the switches that change which sources it has. */
export function SessionPreviewView({ view }: { view: ListView | undefined }) {
  const { data: preview } = useSessionPreview();
  const rowOf = useLinkRow(view);
  const folded = usePreview((s) => s.folded);
  const blocks = useRef<HTMLOListElement>(null);
  useHeightGlide(blocks, folded);
  if (!preview) return null;
  return (
    <article className="detail session-preview" aria-label="Session Preview">
      <PreviewHead preview={preview} />
      <Layers layers={preview.layers} />
      <ol ref={blocks} className="preview-blocks" aria-label="Blocks">
        {preview.blocks.map((block) => (
          <Block key={block.key} block={block} rowOf={rowOf} folded={folded.includes(block.key)} />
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
        {preview.delta && <span className="preview-delta"> · {preview.delta} in this preview</span>}
      </p>
      <p className="detail-head__lead">{preview.lead}</p>
    </DetailHead>
  );
}

/** One switch per source; state by color, so a switch keeps its size. Reset Preview keeps its slot. */
function Layers({ layers }: { layers: PreviewLayer[] }) {
  const switched = layers.some((layer) => layer.switched);
  return (
    <section className="detail-section" aria-label="Sources">
      <div className="preview-layers__head">
        <h3 className="detail-section__title">Sources</h3>
        <button
          type="button"
          className="link-btn preview-layers__all"
          style={{ visibility: switched ? "visible" : "hidden" }}
          aria-hidden={!switched}
          tabIndex={switched ? 0 : -1}
          onClick={() => run(RESET)}
        >
          Reset Preview
        </button>
      </div>
      <div className="preview-layers" role="group" aria-label="Sources in the preview">
        {layers.map((layer) => (
          <button
            key={layer.key}
            type="button"
            className={layer.turnedOff ? "layer-chip layer-chip--turned-off" : "layer-chip"}
            aria-pressed={layer.on}
            title={layer.hint}
            onClick={() => run(`${INCLUDE_PREFIX}${layer.key}`)}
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

function Block({ block, rowOf, folded }: { block: PreviewBlock; rowOf: RowOf; folded: boolean }) {
  const toggleFolded = usePreview((s) => s.toggleFolded);
  const foldable = block.content.length > 0;
  return (
    <li className="preview-block">
      <div className="preview-block__head">
        <FoldButton title={block.title} folded={folded} foldable={foldable} onToggle={() => toggleFolded(block.key)} />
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
      {foldable && !folded && (
        <div className="preview-block__body">
          <BlockText content={block.content} rowOf={rowOf} />
          {block.note && <p className="preview-block__note">{block.note}</p>}
        </div>
      )}
    </li>
  );
}

/** Folds a block's text; it keeps its slot in blocks without text, so the titles line up. */
function FoldButton({ title, folded, foldable, onToggle }: {
  title: string;
  folded: boolean;
  foldable: boolean;
  onToggle: () => void;
}) {
  return (
    <button
      type="button"
      className={folded ? "preview-block__fold" : "preview-block__fold preview-block__fold--open"}
      style={{ visibility: foldable ? "visible" : "hidden" }}
      aria-expanded={!folded}
      aria-label={`Text of ${title}`}
      onClick={onToggle}
    >
      <ChevronRight size={12} aria-hidden />
    </button>
  );
}
