import { useEffect, useRef, type MouseEvent } from "react";
import { ChevronRight } from "lucide-react";
import type { ListRow } from "../api";
import { GlyphIcon } from "../lib/icons";
import { indentStyle } from "../lib/indent";

/** One row: icon, name, the muted detail and one number; "+x when used" only while selected. A folder row folds
 *  what is below it; a right-click opens the row's menu. Outside the highlighted category it fades. */
export function ListRowView({ row, selected, folded, faded, onSelect, onToggleFold, onContextMenu }: {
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
  const classes = ["list-row", selected && "list-row--selected", row.dimmed && "list-row--dimmed", folder && "list-row--folder", faded && "list-row--faded"];
  return (
    <div
      ref={ref}
      role="option"
      aria-selected={folder ? undefined : selected}
      aria-expanded={folder ? !folded : undefined}
      aria-label={row.name}
      aria-description={row.detail || undefined}
      data-glide={row.id}
      className={classes.filter(Boolean).join(" ")}
      style={indentStyle(row.depth)}
      title={row.tooltip ?? undefined}
      onClick={() => (folder ? onToggleFold(row.id) : onSelect(row))}
      onContextMenu={(e) => onContextMenu(row, e)}
    >
      <span className={`list-row__chevron${folder && !folded ? " list-row__chevron--open" : ""}`} aria-hidden>
        {folder && <ChevronRight size={12} />}
      </span>
      <span className="list-row__icon">
        <GlyphIcon icon={row.icon} size={15} />
      </span>
      <span className="list-row__name">{row.name}</span>
      {row.detail && <span className="list-row__detail">{row.detail}</span>}
      <span className="list-row__figures">
        {selected && row.whenUsed && <span className="list-row__when-used">{row.whenUsed}</span>}
        <span className="list-row__figure">{row.figure}</span>
      </span>
    </div>
  );
}
