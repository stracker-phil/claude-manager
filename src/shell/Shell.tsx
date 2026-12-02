import { Sidebar as SidebarShell, Splitter } from "@burrow/ui";
import { useRef, type CSSProperties, type ReactNode } from "react";
import { DetailPane } from "../detail/DetailPane";
import { DetailStrip } from "../detail/DetailStrip";
import { ItemList } from "../list/ItemList";
import { ListStrip } from "../list/ListStrip";
import { LoadLegend } from "../list/LoadDot";
import { useList } from "../list/state";
import { useCurrentListView } from "../list/useCurrentListView";
import { SessionList, SessionsStrip } from "../sessions/SessionList";
import { CostSummary } from "../sidebar/CostSummary";
import { Sidebar } from "../sidebar/Sidebar";
import { useStore } from "../state/store";
import { Toolbar } from "./Toolbar";
import { usePaneLayout } from "./usePaneLayout";

/** What the detail keeps of the content panel at least: `--detail-min-width` in shell.css. */
function detailMinWidth(panel: HTMLElement): number {
  return parseFloat(getComputedStyle(panel).getPropertyValue("--detail-min-width")) || 0;
}

/** The main window's frame; every empty strip drags the window. `status` fills the status bar. The sidebar's and the
 *  list's widths follow their drag handles and are kept in `ui.json`. */
export function Shell({ status }: { status?: ReactNode }) {
  const sidebarHidden = useStore((s) => s.sidebarHidden);
  const filesMode = useList((s) => s.mode === "files");
  const sessions = useList((s) => s.sidebar.kind === "sessionPreview");
  const view = useCurrentListView();
  const { layout, widths, resize, commit } = usePaneLayout();
  const panel = useRef<HTMLElement>(null);
  const style = widths ? ({ "--sidebar-width": `${widths.sidebar}px`, "--list-width": `${widths.list}px` } as CSSProperties) : undefined;
  // The list may take what the detail leaves; the sidebar what the list and the detail leave.
  const listRoom = () => (panel.current ? panel.current.clientWidth - detailMinWidth(panel.current) : Infinity);
  const sidebarRoom = () => (widths ? widths.sidebar + listRoom() - widths.list : Infinity);
  return (
    <div className={`shell${sidebarHidden ? " shell--sidebar-hidden" : ""}`} style={style}>
      {!sidebarHidden && (
        <SidebarShell footer={<CostSummary />}>
          <Sidebar view={view} />
        </SidebarShell>
      )}
      {!sidebarHidden && layout && widths && (
        <Splitter
          axis="x"
          label="Sidebar Width"
          className="pane-splitter pane-splitter--sidebar"
          size={widths.sidebar}
          min={layout.sidebar.min}
          max={Math.min(layout.sidebar.max, sidebarRoom())}
          onResize={(sidebar) => resize({ sidebar })}
          onCommit={(sidebar) => commit({ sidebar })}
          onReset={() => commit({ sidebar: layout.sidebar.default })}
        />
      )}
      <div className="shell__content">
        <header className="toolbar" aria-label="Toolbar" data-tauri-drag-region>
          <Toolbar />
        </header>
        <main ref={panel} className="content-panel">
          <section className="pane list-pane" aria-label={sessions ? "Sessions" : "Items"}>
            <div className="pane__strip list-pane__strip" data-tauri-drag-region>
              {sessions ? <SessionsStrip /> : <ListStrip view={view} />}
            </div>
            <div className="pane__body scroller">
              {sessions ? <SessionList /> : <ItemList view={view} />}
            </div>
            {filesMode && !sessions && <LoadLegend />}
          </section>
          {layout && widths && (
            <Splitter
              axis="x"
              label="List Width"
              className="pane-splitter pane-splitter--list"
              size={widths.list}
              min={layout.list.min}
              max={Math.min(layout.list.max, listRoom())}
              onResize={(list) => resize({ list })}
              onCommit={(list) => commit({ list })}
              onReset={() => commit({ list: layout.list.default })}
            />
          )}
          <section className="pane detail-pane" aria-label="Detail">
            <div className="pane__strip detail-pane__strip" data-tauri-drag-region>
              <DetailStrip view={view} />
            </div>
            <div className="pane__body scroller detail-pane__body" tabIndex={-1}>
              <DetailPane view={view} />
            </div>
          </section>
        </main>
        <footer className="status-bar" aria-label="Status" data-tauri-drag-region>
          {status}
        </footer>
      </div>
    </div>
  );
}
