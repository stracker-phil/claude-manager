/** Settings building blocks: groups of rows, label left and control right. */
import { Clipboard } from "lucide-react";
import { createContext, useContext, useEffect, useRef, type ReactNode } from "react";
import { useStore } from "../state/store";

/** The row Settings was opened at, a new object per request, so opening the same row again reveals it again. */
export interface RevealTarget {
  id: string;
  /** Revealed instead while the row isn't shown. */
  under?: string;
}

export const ScrollTarget = createContext<RevealTarget | undefined>(undefined);

interface RevealState {
  revealed: boolean;
  fallback?: HTMLElement;
}

/** Per request: whether its row was revealed, and the `under` element that waits in case it isn't shown. */
const reveals = new WeakMap<RevealTarget, RevealState>();

function scrollAndHighlight(element: HTMLElement) {
  element.scrollIntoView?.({ block: "start" });
  element.classList.remove("found");
  void element.offsetWidth; // restarts the highlight
  element.classList.add("found");
}

/** Scrolls to and highlights the element when Settings was opened at `anchor`. */
export function useScrollTarget<E extends HTMLElement>(anchor: string | undefined) {
  const target = useContext(ScrollTarget);
  const ref = useRef<E>(null);
  useEffect(() => {
    const element = ref.current;
    if (!anchor || !target || !element) return;
    const state = reveals.get(target) ?? { revealed: false };
    reveals.set(target, state);
    if (state.revealed) return;
    if (anchor === target.id) {
      state.revealed = true;
      state.fallback?.classList.remove("found");
      scrollAndHighlight(element);
    } else if (anchor === target.under && !state.fallback) {
      state.fallback = element;
      // After this render's effects: the row itself may be shown further down and take the highlight.
      queueMicrotask(() => {
        if (!state.revealed) scrollAndHighlight(element);
      });
    }
  }, [anchor, target]);
  return ref;
}

/** A group with its heading and an optional description above it; hairlines between its rows. */
export function Group({ title, description, anchor, children }: { title?: string; description?: ReactNode; anchor?: string; children: ReactNode }) {
  const ref = useScrollTarget<HTMLElement>(anchor);
  return (
    <section ref={ref} className="settings-group" aria-label={title} data-anchor={anchor}>
      {title && <h3>{title}</h3>}
      {description && <p className="settings-group-desc">{description}</p>}
      <div className="settings-card">{children}</div>
    </section>
  );
}

interface RowProps {
  label: string;
  description?: ReactNode;
  /** The row id the page registers. */
  anchor?: string;
  /** The control goes below the label instead of beside it. */
  stacked?: boolean;
  /** Dimmed: it has no effect with the current settings. */
  disabled?: boolean;
  children?: ReactNode;
}

/** One row: label and description on the left, the control (a value, a `.btn`, a field) on the right. */
export function Row({ label, description, anchor, stacked, disabled, children }: RowProps) {
  const ref = useScrollTarget<HTMLDivElement>(anchor);
  const className = ["settings-row", stacked && "stacked", disabled && "disabled"].filter(Boolean).join(" ");
  return (
    <div ref={ref} className={className} data-anchor={anchor}>
      <div className="settings-row-text">
        <div className="settings-row-label">{label}</div>
        {description && <div className="settings-row-desc">{description}</div>}
      </div>
      <div className="settings-row-control">{children}</div>
    </div>
  );
}

/** A value a click copies, with a toast; the clipboard shows on hover (docs/ux.md → Settings, Status). */
export function CopyValue({ label, text }: { label: string; text: string }) {
  const copy = () => {
    navigator.clipboard.writeText(text).then(
      () => useStore.getState().toast("success", `Copied ${label.toLowerCase()}`),
      () => useStore.getState().toast("error", `Could not copy the ${label.toLowerCase()}`),
    );
  };
  return (
    <button type="button" className="settings-copy" aria-label={`Copy ${label}: ${text}`} onClick={copy}>
      <span className="settings-value">{text}</span>
      <Clipboard size={12} aria-hidden="true" />
    </button>
  );
}
