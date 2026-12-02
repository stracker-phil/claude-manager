import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useStore, type Toast } from "../state/store";

const AUTO_DISMISS_MS = { success: 2500, info: 4000, error: 8000 };
/** A toast with an action (Undo) stays long enough to reach it. */
const ACTION_DISMISS_MS = 10_000;

function onVisibilityChange(changed: () => void) {
  document.addEventListener("visibilitychange", changed);
  return () => document.removeEventListener("visibilitychange", changed);
}

/** False while the window is hidden or covered, so nothing times out unseen. */
function usePageVisible(): boolean {
  return useSyncExternalStore(onVisibilityChange, () => document.visibilityState === "visible");
}

function ToastItem({ toast }: { toast: Toast }) {
  const dismiss = useStore((s) => s.dismissToast);
  const visible = usePageVisible();
  const ttl = toast.action ? (toast.action.ttlMs ?? ACTION_DISMISS_MS) : AUTO_DISMISS_MS[toast.kind];
  const left = useRef(ttl);
  // A repeat (count up) starts the full time again.
  useEffect(() => {
    left.current = ttl;
  }, [toast, ttl]);
  // The time runs only while the window is seen; an error from the tray or the CLI waits for it.
  useEffect(() => {
    if (!visible) return;
    const started = Date.now();
    const timer = setTimeout(() => dismiss(toast.id), left.current);
    return () => {
      clearTimeout(timer);
      left.current -= Date.now() - started;
    };
  }, [toast, visible, dismiss]);
  const [details, setDetails] = useState(false);
  const Icon = toast.kind === "error" ? AlertTriangle : toast.kind === "success" ? CheckCircle2 : Info;
  const [headline, ...rest] = toast.kind === "error" ? errorLines(toast.message) : [toast.message];
  return (
    <div className={`toast ${toast.kind}`} role={toast.kind === "error" ? "alert" : "status"}>
      <Icon size={16} />
      <span className="text">
        {toast.kind === "error" && <strong className="toast-title">Something went wrong{toast.count > 1 ? ` (×${toast.count})` : ""}</strong>}
        {toast.kind !== "error" && toast.count > 1 && <span className="toast-count">×{toast.count} </span>}
        <span>{headline}</span>
        {rest.length > 0 && (
          <>
            {" "}
            <button className="link-btn" onClick={() => setDetails((d) => !d)}>
              {details ? "Hide details" : "Details"}
            </button>
            {details && <pre className="toast-details scroller">{rest.join("\n")}</pre>}
          </>
        )}
      </span>
      {toast.action && (
        <button
          className="link-btn toast-action"
          onClick={() => {
            dismiss(toast.id);
            toast.action?.run();
          }}
        >
          {toast.action.label}
        </button>
      )}
      <button className="icon-btn icon-btn--tiny" aria-label="Dismiss" onClick={() => dismiss(toast.id)}>
        <X size={13} />
      </button>
    </div>
  );
}

/** First line is the headline; the raw remainder (stack, SQL, codes) hides behind "Details". */
function errorLines(message: string): string[] {
  const clean = message.replace(/^Unexpected error:\s*/, "").trim();
  const [first, ...rest] = clean.split(/\n+/);
  const headline = first.length > 160 ? `${first.slice(0, 157)}…` : first;
  const detail = [first.length > 160 ? first : null, ...rest].filter((l): l is string => !!l);
  return [headline, ...detail];
}

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  return (
    <div className="toasts">
      {toasts.map((t) => (
        <ToastItem key={t.id} toast={t} />
      ))}
    </div>
  );
}
