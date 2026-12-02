import { useEffect, useRef, type RefObject } from "react";
import { overlayTakesKeys } from "@burrow/ui";
import type { ListRow } from "../api";
import { isTextInput } from "../commands/registry";
import { focusList } from "../lib/focus";
import { useStore } from "../state/store";
import { rowStartingWith } from "./rows";

/** Letters typed within this time add to the type-to-select prefix. */
const TYPE_AHEAD_MS = 900;

/** Something else owns the keys: a field, a menu, the palette or a sheet. */
function keysTaken(target: EventTarget | null): boolean {
  if (useStore.getState().paletteOpen || overlayTakesKeys() || isTextInput(target)) return true;
  return target instanceof Element && !!target.closest('[role="menu"], [role="dialog"], [role="alertdialog"]');
}

/** Moves the selection one row down or up, clamped to the list; the first row when nothing is selected. */
function step(e: KeyboardEvent, rows: ListRow[], at: number, select: (row: ListRow) => void) {
  e.preventDefault();
  const delta = e.key === "ArrowDown" ? 1 : -1;
  const index = at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + delta));
  const next = rows[index];
  if (next) select(next);
  focusList();
}

interface Typed {
  prefix: string;
  at: number;
}

/** Selects the next row starting with the letters typed in quick succession. */
function typeAhead(e: KeyboardEvent, typed: Typed, rows: ListRow[], at: number, select: (row: ListRow) => void): Typed {
  const now = performance.now();
  const continues = now - typed.at < TYPE_AHEAD_MS;
  const prefix = (continues ? typed.prefix : "") + e.key;
  const from = continues ? Math.max(at, 0) : at + 1;
  const found = rowStartingWith(rows, prefix, from);
  if (found) {
    e.preventDefault();
    select(found);
  }
  return { prefix, at: now };
}

/** Arrow keys move the selection wherever the keys are, unless something else uses them; letters typed while the
 *  list has the focus select the next row starting with them, and ↵ runs `onEnter` (Edit) then. */
export function useListKeys(
  list: RefObject<HTMLElement | null>,
  rows: ListRow[],
  selected: string | null,
  select: (row: ListRow) => void,
  onEnter?: () => void,
) {
  const typed = useRef<Typed>({ prefix: "", at: 0 });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || keysTaken(e.target)) return;
      const at = rows.findIndex((row) => row.id === selected);
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        step(e, rows, at, select);
        return;
      }
      if (document.activeElement !== list.current) return;
      if (e.key === "Enter" && !e.shiftKey && onEnter) {
        e.preventDefault();
        onEnter();
        return;
      }
      if (e.key.length !== 1 || e.key === " ") return;
      typed.current = typeAhead(e, typed.current, rows, at, select);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [list, rows, selected, select, onEnter]);
}
