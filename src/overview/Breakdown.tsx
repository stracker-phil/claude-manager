import { useRef, useState } from "react";
import { ChevronRight } from "lucide-react";
import type { BreakdownCategory, Category } from "../api";
import { CategoryDot } from "../lib/categories";
import { useHeightGlide } from "../lib/motion";
import { LinkRow, linkKey, type RowOf } from "./links";

/** The every-session cost by category; a category unfolds into its items, most expensive first. */
export function Breakdown({ categories, rowOf }: {
  categories: BreakdownCategory[];
  rowOf: RowOf;
}) {
  const [open, setOpen] = useState<Partial<Record<Category, true>>>({});
  const list = useRef<HTMLUListElement>(null);
  useHeightGlide(list, open);
  const toggle = (category: Category) =>
    setOpen((was) => {
      const next = { ...was };
      if (next[category]) delete next[category];
      else next[category] = true;
      return next;
    });
  return (
    <section className="detail-section" aria-label="Breakdown">
      <h3 className="detail-section__title">Breakdown</h3>
      <ul ref={list} className="breakdown">
        {categories.map((entry) => {
          const expanded = !!open[entry.category];
          const foldable = entry.items.length > 0;
          return (
            <li key={entry.category} className="breakdown__category">
              <button
                type="button"
                className="breakdown__row"
                aria-expanded={foldable ? expanded : undefined}
                title={entry.note ?? undefined}
                onClick={() => foldable && toggle(entry.category)}
              >
                <span className={`breakdown__chevron${expanded ? " breakdown__chevron--open" : ""}`} aria-hidden>
                  {foldable && <ChevronRight size={12} />}
                </span>
                <CategoryDot category={entry.category} />
                <span className="breakdown__label">{entry.label}</span>
                <span className="breakdown__percent">{entry.percent}</span>
                <span className="breakdown__amount">{entry.amount}</span>
              </button>
              {expanded && (
                <div className="breakdown__items">
                  {entry.items.map((item) => (
                    <LinkRow key={linkKey(item.link)} link={item.link} row={rowOf(item.link)} figure={item.amount} depth={1} />
                  ))}
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
