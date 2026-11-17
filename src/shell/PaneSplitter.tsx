import { useRef, type PointerEvent } from "react";
import type { WidthLimits } from "../api";

/** The edge between two panes: dragging it sets the width of the pane before it within `limits` (and `room()`, the
 *  most the window leaves), a double-click puts the default back. */
export function PaneSplitter({ label, className, width, limits, room, onResize, onCommit }: {
  label: string;
  className: string;
  width: number;
  limits: WidthLimits;
  /** The widest the pane may get in the window as it is now. */
  room: () => number;
  onResize: (width: number) => void;
  onCommit: (width: number) => void;
}) {
  const drag = useRef<{ x: number; width: number; last: number } | null>(null);
  const clamp = (value: number) => Math.round(Math.max(limits.min, Math.min(limits.max, room(), value)));
  const start = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, width, last: width };
    document.documentElement.classList.add("is-resizing");
  };
  const move = (e: PointerEvent<HTMLDivElement>) => {
    const current = drag.current;
    if (!current) return;
    current.last = clamp(current.width + e.clientX - current.x);
    onResize(current.last);
  };
  const end = () => {
    const current = drag.current;
    drag.current = null;
    document.documentElement.classList.remove("is-resizing");
    if (current && current.last !== current.width) onCommit(current.last);
  };
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={width}
      aria-valuemin={limits.min}
      aria-valuemax={limits.max}
      className={`pane-splitter ${className}`}
      onPointerDown={start}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
      onDoubleClick={() => onCommit(limits.default)}
    />
  );
}
