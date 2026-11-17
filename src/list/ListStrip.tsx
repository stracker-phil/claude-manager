import { useEffect, useRef } from "react";
import { ArrowDownWideNarrow, Search, Zap } from "lucide-react";
import { useList } from "./state";

function SearchField() {
  const search = useList((s) => s.search);
  const setSearch = useList((s) => s.setSearch);
  const focusRequest = useList((s) => s.searchFocus);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (focusRequest === 0) return;
    field.current?.focus();
    field.current?.select();
  }, [focusRequest]);
  return (
    <label className="search-field">
      <Search size={14} aria-hidden />
      <input
        ref={field}
        type="search"
        aria-label="Search"
        placeholder="Search"
        value={search}
        onChange={(e) => setSearch(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape" && search) {
            e.stopPropagation();
            setSearch("");
          }
        }}
      />
    </label>
  );
}

/** A list toggle: on shows by color only, so it keeps its size (docs/ux.md → Stable controls). */
function Toggle({ on, label, onToggle, children }: { on: boolean; label: string; onToggle: () => void; children: React.ReactNode }) {
  return (
    <button type="button" className="icon-btn list-toggle" aria-pressed={on} aria-label={label} title={label} onClick={onToggle}>
      {children}
    </button>
  );
}

/** The list pane's strip: the search, Every Session Only and Sort by Cost. */
export function ListStrip() {
  const everySessionOnly = useList((s) => s.everySessionOnly);
  const sortByCost = useList((s) => s.sortByCost);
  const toggleEverySessionOnly = useList((s) => s.toggleEverySessionOnly);
  const toggleSortByCost = useList((s) => s.toggleSortByCost);
  return (
    <>
      <SearchField />
      <Toggle on={everySessionOnly} label="Every Session Only" onToggle={toggleEverySessionOnly}>
        <Zap size={15} aria-hidden />
      </Toggle>
      <Toggle on={sortByCost} label="Sort by Cost" onToggle={toggleSortByCost}>
        <ArrowDownWideNarrow size={15} aria-hidden />
      </Toggle>
    </>
  );
}
