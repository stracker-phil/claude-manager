import { useCallback, useEffect, useState } from "react";
import { api, type PaneLayout, type PaneWidths } from "../api";

/** The pane widths as dragged, read from `ui.json` once; `resize` shows a width while dragging, `commit` saves it
 *  (Rust keeps it within its limits and answers with what it saved). */
export function usePaneLayout() {
  const [layout, setLayout] = useState<PaneLayout | null>(null);
  const [live, setLive] = useState<PaneWidths | null>(null);
  useEffect(() => {
    let alive = true;
    void api
      .paneLayout()
      .then((read) => alive && setLayout(read))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
  const widths = live ?? layout?.widths ?? null;
  const resize = useCallback((patch: Partial<PaneWidths>) => {
    setLive((current) => (layout ? { ...(current ?? layout.widths), ...patch } : current));
  }, [layout]);
  const commit = useCallback(
    (patch: Partial<PaneWidths>) => {
      if (!layout) return;
      const next = { ...(live ?? layout.widths), ...patch };
      setLive(next);
      void api
        .setPaneWidths(next)
        .then((saved) => {
          setLayout(saved);
          setLive(null);
        })
        .catch(() => setLive(null));
    },
    [layout, live],
  );
  return { layout, widths, resize, commit };
}
