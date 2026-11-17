import type { ReactNode } from "react";
import { useStore } from "../state/store";

/** The main window's frame; every empty strip drags the window. `status` fills the status bar. */
export function Shell({ status }: { status?: ReactNode }) {
  const sidebarHidden = useStore((s) => s.sidebarHidden);
  return (
    <div className={`shell${sidebarHidden ? " shell--sidebar-hidden" : ""}`}>
      {!sidebarHidden && (
        <aside className="sidebar" aria-label="Sidebar">
          <div className="sidebar__strip" data-tauri-drag-region />
          <div className="sidebar__body scroller" />
        </aside>
      )}
      <div className="shell__content">
        <header className="toolbar" aria-label="Toolbar" data-tauri-drag-region />
        <main className="content-panel">
          <section className="pane list-pane" aria-label="Items">
            <div className="pane__strip" data-tauri-drag-region />
            <div className="pane__body scroller">
              <p className="empty-state">No environment open yet.</p>
            </div>
          </section>
          <section className="pane detail-pane" aria-label="Detail">
            <div className="pane__strip" data-tauri-drag-region />
            <div className="pane__body scroller">
              <p className="empty-state">Select an item to see what it loads and what it costs.</p>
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
