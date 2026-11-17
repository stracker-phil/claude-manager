import type { ReactNode } from "react";
import { LayoutDashboard, ListStart } from "lucide-react";
import type { ListView, SidebarGroup, SidebarMode, SidebarSelection } from "../api";
import { GlyphIcon } from "../lib/icons";
import { useList } from "../list/state";
import { groupTerm, tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";

const MODES: { mode: SidebarMode; label: string }[] = [
  { mode: "sources", label: "Sources" },
  { mode: "types", label: "Types" },
  { mode: "files", label: "Files" },
];

function sameSelection(a: SidebarSelection, b: SidebarSelection): boolean {
  return a.kind === b.kind && (a.kind !== "group" || (b.kind === "group" && a.key === b.key));
}

function SidebarRow({ selection, icon, label, count, tooltip, dimmed }: {
  selection: SidebarSelection;
  icon: ReactNode;
  label: string;
  count?: string;
  tooltip?: string | null;
  /** Nothing in it loads (a plugin that is off). */
  dimmed?: boolean;
}) {
  const selected = useList((s) => sameSelection(s.sidebar, selection));
  const selectSidebar = useList((s) => s.selectSidebar);
  return (
    <button
      type="button"
      className={`sidebar-row${selected ? " sidebar-row--selected" : ""}${dimmed ? " sidebar-row--dimmed" : ""}`}
      aria-current={selected || undefined}
      title={tooltip ?? undefined}
      onClick={() => selectSidebar(selection)}
    >
      <span className="sidebar-row__icon">{icon}</span>
      <span className="sidebar-row__label">{label}</span>
      {count !== undefined && <span className="sidebar-row__count">{count}</span>}
    </button>
  );
}

/** Sources / Types / Files: one segment per mode, the current one raised. */
function ModeSwitch() {
  const mode = useList((s) => s.mode);
  const setMode = useList((s) => s.setMode);
  return (
    <div className="mode-switch" role="group" aria-label="List items by">
      {MODES.map((option) => (
        <button key={option.mode} type="button" aria-pressed={mode === option.mode} onClick={() => setMode(option.mode)}>
          {option.label}
        </button>
      ))}
    </div>
  );
}

/** All Items (All Locations in Files mode): everything the groups below count. */
function AllRow({ group }: { group: SidebarGroup }) {
  return (
    <SidebarRow selection={{ kind: "all" }} icon={<GlyphIcon icon={group.icon} />} label={group.label} count={group.countLabel} />
  );
}

function GroupRow({ group }: { group: SidebarGroup }) {
  const mode = useList((s) => s.mode);
  const define = useGlossary();
  const term = groupTerm(mode, group.key);
  return (
    <SidebarRow
      selection={{ kind: "group", key: group.key }}
      icon={<GlyphIcon icon={group.icon} />}
      label={group.label}
      count={group.countLabel}
      tooltip={tooltip(group.tooltip, term && define(term))}
      dimmed={group.dimmed}
    />
  );
}

/** The environment overview and session preview, the mode switch, All Items and the mode's groups with their
 *  counts (docs/ux.md → Main window). Until the first list arrives the groups are left out, the rest stays. */
export function Sidebar({ view }: { view: ListView | undefined }) {
  const define = useGlossary();
  return (
    <div className="sidebar-content">
      <div className="sidebar-section">
        <SidebarRow selection={{ kind: "environment" }} icon={<LayoutDashboard size={16} aria-hidden />} label="Environment" tooltip={define("environment")} />
        <SidebarRow selection={{ kind: "sessionPreview" }} icon={<ListStart size={16} aria-hidden />} label="Session Preview" tooltip={define("session-preview")} />
      </div>
      <ModeSwitch />
      {view && <AllRow group={view.all} />}
      {view?.sidebar.map((section) => (
        <div key={section.title ?? ""} className="sidebar-section" role="group" aria-label={section.title ?? undefined}>
          {section.title && <div className="sidebar-section__title">{section.title}</div>}
          {section.groups.map((group) => (
            <GroupRow key={group.key} group={group} />
          ))}
        </div>
      ))}
    </div>
  );
}
