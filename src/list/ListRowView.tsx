import { memo, useEffect, useRef, type MouseEvent } from "react";
import { ChevronRight } from "lucide-react";
import type { ListRow } from "../api";
import { GlyphIcon } from "../lib/icons";
import { indentStyle } from "../lib/indent";
import { LoadDot } from "./LoadDot";

/** Items and files take two lines (the second from Rust); imports and folders one. */
const twoLines = (row: ListRow) => row.kind === "item" || row.kind === "file";

/** One row: icon, name with the muted detail, the second line, and the figure with "+x when used" below it while
 *  selected. A file shows its load dot in the chevron's slot; a folder row folds what is below it; a right-click
 *  opens the row's menu. Outside the highlighted category it fades. Memoized: moving the selection renders the two
 *  rows it touches, not the whole list. */
export const ListRowView = memo(function ListRowView({ row, selected, folded, faded, onSelect, onToggleFold, onContextMenu }: {
  row: ListRow;
  selected: boolean;
  folded: boolean;
  /** Outside the donut's highlighted category. */
  faded?: boolean;
  onSelect: (row: ListRow) => void;
  onToggleFold: (id: string) => void;
  onContextMenu: (row: ListRow, e: MouseEvent) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (selected) ref.current?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);
  const folder = row.kind === "folder";
  const tall = twoLines(row);
  const classes = [
    "list-row",
    tall && "list-row--tall",
    selected && "list-row--selected",
    row.dimmed && "list-row--dimmed",
    folder && "list-row--folder",
    faded && "list-row--faded",
  ];
  const description = [row.detail, row.description].filter(Boolean).join(" · ");
  return (
    <div
      ref={ref}
      role="option"
      aria-selected={folder ? undefined : selected}
      aria-expanded={folder ? !folded : undefined}
      aria-label={row.name}
      aria-description={description || undefined}
      data-glide={row.id}
      className={classes.filter(Boolean).join(" ")}
      style={indentStyle(row.depth)}
      title={row.tooltip ?? undefined}
      onClick={() => (folder ? onToggleFold(row.id) : onSelect(row))}
      onContextMenu={(e) => onContextMenu(row, e)}
    >
      <span className={`list-row__chevron${folder && !folded ? " list-row__chevron--open" : ""}`} aria-hidden={!row.load}>
        {folder && <ChevronRight size={12} />}
        {row.load && <LoadDot load={row.load} />}
      </span>
      <span className="list-row__icon">
        <GlyphIcon icon={row.icon} size={16} />
      </span>
      <span className="list-row__text">
        <span className="list-row__title">
          <span className="list-row__name">{row.name}</span>
          {row.detail && <span className="list-row__detail">{row.detail}</span>}
        </span>
        {tall && <span className={`list-row__description${row.warning ? " list-row__description--warning" : ""}`}>{row.description}</span>}
      </span>
      <span className="list-row__figures">
        <span className="list-row__figure">{row.figure}</span>
        {selected && row.whenUsed && <span className="list-row__when-used">{row.whenUsed}</span>}
      </span>
    </div>
  );
});
