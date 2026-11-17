import { useEffect, useRef, type CSSProperties } from "react";
import { ChevronRight } from "lucide-react";
import type { ListRow } from "../api";
import { GlyphIcon } from "../lib/icons";

/** Each level of nesting moves a row in by this much. */
const INDENT_PX = 16;

/** One row: icon, name, the muted detail and one number; "+x when used" only while selected. A folder row folds
 *  what is below it. */
export function ListRowView({ row, selected, folded, onSelect, onToggleFold }: {
  row: ListRow;
  selected: boolean;
  folded: boolean;
  onSelect: (row: ListRow) => void;
  onToggleFold: (id: string) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (selected) ref.current?.scrollIntoView?.({ block: "nearest" });
  }, [selected]);
  const folder = row.kind === "folder";
  const classes = ["list-row", selected && "list-row--selected", row.dimmed && "list-row--dimmed", folder && "list-row--folder"];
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
      style={{ "--depth-indent": `${row.depth * INDENT_PX}px` } as CSSProperties}
      title={row.tooltip ?? undefined}
      onClick={() => (folder ? onToggleFold(row.id) : onSelect(row))}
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
