import type { MouseEvent } from "react";
import { History, LayoutDashboard } from "lucide-react";
import type { ListView, SidebarGroup, SidebarMode, SidebarSelection } from "../api";
import { openContextMenu, SegmentedControl, SidebarRow, SidebarSection, type SidebarRowProps } from "@burrow/ui";
import { rowCommandTitle } from "../commands/rowCommands";
import { GlyphIcon } from "../lib/icons";
import { useList } from "../list/state";
import { openPluginRemoval } from "../operations/removal";
import { groupTerm, tooltip } from "../navigation/glossary";
import { useGlossary } from "../queries/useNavigation";

const MODES: readonly SidebarMode[] = ["sources", "types", "files"];

function sameSelection(a: SidebarSelection, b: SidebarSelection): boolean {
  return a.kind === b.kind && (a.kind !== "group" || (b.kind === "group" && a.key === b.key));
}

/** A sidebar row that shows `selection` in the list and the detail. */
function SelectionRow({ selection, count, tooltip, ...row }: {
  selection: SidebarSelection;
  count?: string;
  tooltip?: string | null;
} & Pick<SidebarRowProps, "icon" | "label" | "dimmed" | "onContextMenu">) {
  const selected = useList((s) => sameSelection(s.sidebar, selection));
  const selectSidebar = useList((s) => s.selectSidebar);
  return (
    <SidebarRow
      {...row}
      selected={selected}
      title={tooltip ?? undefined}
      trailing={count !== undefined && <span className="sidebar-row__count">{count}</span>}
      onSelect={() => selectSidebar(selection)}
    />
  );
}

/** Sources / Types / Files: one segment per mode, the current one raised. */
function ModeSwitch() {
  const mode = useList((s) => s.mode);
  const setMode = useList((s) => s.setMode);
  return (
    <SegmentedControl className="mode-switch" label="List items by" options={MODES} value={mode} onChange={setMode} />
  );
}

/** All Items (All Locations in Files mode): everything the groups below count. */
function AllRow({ group }: { group: SidebarGroup }) {
  return (
    <SelectionRow selection={{ kind: "all" }} icon={<GlyphIcon icon={group.icon} />} label={group.label} count={group.countLabel} />
  );
}

/** A plugin group's menu: uninstalling the plugin. */
function openPluginMenu(e: MouseEvent, group: SidebarGroup) {
  const plugin = group.plugin;
  openContextMenu(e, [{ text: rowCommandTitle("plugin.uninstall"), danger: true, run: () => void openPluginRemoval(plugin, group.key) }], group.label);
}

function GroupRow({ group }: { group: SidebarGroup }) {
  const mode = useList((s) => s.mode);
  const define = useGlossary();
  const term = groupTerm(mode, group.key);
  return (
    <SelectionRow
      selection={{ kind: "group", key: group.key }}
      icon={<GlyphIcon icon={group.icon} />}
      label={group.label}
      count={group.countLabel}
      tooltip={tooltip(group.tooltip, term && define(term))}
      dimmed={group.dimmed}
      onContextMenu={group.plugin ? (e) => openPluginMenu(e, group) : undefined}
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
        <SelectionRow selection={{ kind: "environment" }} icon={<LayoutDashboard size={16} aria-hidden />} label="Environment" tooltip={define("environment")} />
        <SelectionRow selection={{ kind: "sessionPreview" }} icon={<History size={16} aria-hidden />} label="Sessions" tooltip={define("sessions")} />
      </div>
      <ModeSwitch />
      {view && <AllRow group={view.all} />}
      {view?.sidebar.map((section) => {
        const rows = section.groups.map((group) => <GroupRow key={group.key} group={group} />);
        return section.title ? (
          <SidebarSection key={section.title} title={section.title}>
            {rows}
          </SidebarSection>
        ) : (
          <div key="untitled" className="sidebar-section" role="group">
            {rows}
          </div>
        );
      })}
    </div>
  );
}
