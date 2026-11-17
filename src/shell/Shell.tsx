import type { ReactNode } from "react";
import { DetailPane } from "../detail/DetailPane";
import { DetailStrip } from "../detail/DetailStrip";
import { ItemList } from "../list/ItemList";
import { ListStrip } from "../list/ListStrip";
import { useCurrentListView } from "../list/useCurrentListView";
import { CostSummary } from "../sidebar/CostSummary";
import { Sidebar } from "../sidebar/Sidebar";
import { useStore } from "../state/store";
import { Toolbar } from "./Toolbar";

/** The main window's frame; every empty strip drags the window. `status` fills the status bar. */
export function Shell({ status }: { status?: ReactNode }) {
  const sidebarHidden = useStore((s) => s.sidebarHidden);
  const view = useCurrentListView();
  return (
    <div className={`shell${sidebarHidden ? " shell--sidebar-hidden" : ""}`}>
      {!sidebarHidden && (
        <aside className="sidebar" aria-label="Sidebar">
          <div className="sidebar__strip" data-tauri-drag-region />
          <div className="sidebar__body scroller">
            <Sidebar view={view} />
          </div>
          <CostSummary />
        </aside>
      )}
      <div className="shell__content">
        <header className="toolbar" aria-label="Toolbar" data-tauri-drag-region>
          <Toolbar />
        </header>
        <main className="content-panel">
          <section className="pane list-pane" aria-label="Items">
            <div className="pane__strip list-pane__strip" data-tauri-drag-region>
              <ListStrip />
            </div>
            <div className="pane__body scroller">
              <ItemList view={view} />
            </div>
          </section>
          <section className="pane detail-pane" aria-label="Detail">
            <div className="pane__strip detail-pane__strip" data-tauri-drag-region>
              <DetailStrip view={view} />
            </div>
            <div className="pane__body scroller">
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
