import { ChevronRight, Square, SquareCheck } from "lucide-react";
import type { Align, Block } from "../api";
import { headingElementId, hiddenBlocks } from "./folding";
import { Inlines } from "./Inlines";
import { useDetail } from "./state";

/** The body as rendered Markdown; top-level headings fold what is below them (a chevron on hover). `row` keys
 *  the fold state. */
export function MarkdownView({ row, blocks }: { row: string; blocks: Block[] }) {
  const folded = useDetail((s) => s.folded[row]);
  const toggleFold = useDetail((s) => s.toggleFold);
  const hidden = hiddenBlocks(blocks, folded);
  return (
    <div className="md">
      {blocks.map((block, index) =>
        hidden[index] ? null : block.kind === "heading" ? (
          <Heading key={index} block={block} folded={!!folded?.[block.id]} onToggle={() => toggleFold(row, block.id)} />
        ) : (
          <BlockView key={index} block={block} />
        ),
      )}
    </div>
  );
}

type HeadingBlock = Extract<Block, { kind: "heading" }>;
type ListBlockData = Extract<Block, { kind: "list" }>;
type TableBlockData = Extract<Block, { kind: "table" }>;
type Level = 3 | 4 | 5 | 6;

/** The item's title is the page's h2; the body's headings sit below it. */
function headingTag(level: number) {
  return `h${Math.min(level + 2, 6) as Level}` as const;
}

function Heading({ block, folded, onToggle }: { block: HeadingBlock; folded: boolean; onToggle: () => void }) {
  const Tag = headingTag(block.level);
  return (
    <Tag id={headingElementId(block.id)} className={`md-heading md-heading--${block.level}`}>
      <button
        type="button"
        className={`md-heading__fold${folded ? " md-heading__fold--folded" : ""}`}
        aria-expanded={!folded}
        aria-label={folded ? "Unfold" : "Fold"}
        onClick={onToggle}
      >
        <ChevronRight size={12} aria-hidden />
      </button>
      <Inlines content={block.content} />
    </Tag>
  );
}

/** A block inside a list or quote; their headings don't fold. */
function BlockView({ block }: { block: Block }) {
  switch (block.kind) {
    case "heading": {
      const Tag = headingTag(block.level);
      return (
        <Tag className={`md-heading md-heading--${block.level}`}>
          <Inlines content={block.content} />
        </Tag>
      );
    }
    case "paragraph":
      return (
        <p className="md-paragraph">
          <Inlines content={block.content} />
        </p>
      );
    case "list":
      return <ListBlock block={block} />;
    case "code":
      return (
        <pre className="md-code scroller--x" data-language={block.language ?? undefined}>
          <code>{block.text}</code>
        </pre>
      );
    case "quote":
      return (
        <blockquote className="md-quote">
          <Blocks blocks={block.blocks} />
        </blockquote>
      );
    case "table":
      return <TableBlock block={block} />;
    case "rule":
      return <hr className="md-rule" />;
    case "html":
      return <pre className="md-code md-code--html scroller--x">{block.text}</pre>;
  }
}

function ListBlock({ block }: { block: ListBlockData }) {
  const items = block.items.map((item, index) => (
    <li key={index} className={item.checked === null ? undefined : "md-task"}>
      {item.checked !== null &&
        (item.checked ? (
          <SquareCheck className="md-task__box" size={14} aria-label="Done" />
        ) : (
          <Square className="md-task__box" size={14} aria-label="Open" />
        ))}
      {item.checked === null ? (
        <Blocks blocks={item.blocks} />
      ) : (
        <div className="md-task__body">
          <Blocks blocks={item.blocks} />
        </div>
      )}
    </li>
  ));
  return block.ordered ? (
    <ol className="md-list" start={block.start ?? undefined}>
      {items}
    </ol>
  ) : (
    <ul className="md-list">{items}</ul>
  );
}

function TableBlock({ block }: { block: TableBlockData }) {
  return (
    <div className="md-table-wrap scroller--x">
      <table className="md-table">
        <thead>
          <tr>
            {block.head.map((cell, index) => (
              <th key={index} style={{ textAlign: alignOf(block.align[index]) }}>
                <Inlines content={cell} />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {block.rows.map((row, rowIndex) => (
            <tr key={rowIndex}>
              {row.map((cell, index) => (
                <td key={index} style={{ textAlign: alignOf(block.align[index]) }}>
                  <Inlines content={cell} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Blocks({ blocks }: { blocks: Block[] }) {
  return blocks.map((block, index) => <BlockView key={index} block={block} />);
}

function alignOf(align: Align | undefined) {
  return align === "none" ? undefined : align;
}
