import { ChevronDown, ChevronLeft, ChevronRight, SquareTerminal } from "lucide-react";
import type { MouseEvent } from "react";
import { api, type MenuShortcut, type ProfileInfo, type ProjectInfo } from "../api";
import { bindingLabel } from "../commands/registry";
import { openMenu, type MenuEntry, type MenuItem } from "../components/menu";
import { leaveEditing } from "../editing/actions";
import { GlyphIcon } from "../lib/icons";
import { useHistory } from "../navigation/history";
import { canGoBack, canGoForward, goBack, goForward } from "../navigation/travel";
import { OPEN_PROJECT_COMMAND, PROJECTS_SECTION, projectChoices, type ProjectChoice } from "../palette/goTo";
import { useEnvironment, useProfiles, useRecentProjects } from "../queries/useEnvironment";
import { useLaunchUnavailable } from "../queries/useLaunch";
import { useMenuShortcuts } from "../queries/useMenuShortcuts";
import { attempt } from "../state/attempt";
import { openPalette } from "../state/store";

/** The command's current key, as the menus show it. */
function shortcutLabel(shortcuts: MenuShortcut[] | undefined, command: string): string | undefined {
  const key = shortcuts?.find((shortcut) => shortcut.command === command)?.key;
  return key ? bindingLabel(key) : undefined;
}

/** `label (⌘[)`: a tooltip ends with the command's current key (ADR 0029). */
function withKey(shortcuts: MenuShortcut[] | undefined, label: string, command: string): string {
  const key = shortcutLabel(shortcuts, command);
  return key ? `${label} (${key})` : label;
}

/** Back and Forward through the window's selections; each turns off rather than going away. */
function HistoryButtons({ shortcuts }: { shortcuts: MenuShortcut[] | undefined }) {
  const back = useHistory(canGoBack);
  const forward = useHistory(canGoForward);
  return (
    <div className="toolbar__history" role="group" aria-label="History">
      <button type="button" className="icon-btn toolbar__btn" aria-label="Back" title={withKey(shortcuts, "Back", "page:history.back")} disabled={!back} onClick={goBack}>
        <ChevronLeft size={18} aria-hidden />
      </button>
      <button type="button" className="icon-btn toolbar__btn" aria-label="Forward" title={withKey(shortcuts, "Forward", "page:history.forward")} disabled={!forward} onClick={goForward}>
        <ChevronRight size={18} aria-hidden />
      </button>
    </div>
  );
}

const LAUNCH_COMMAND = "claude:launch";

/** Launch Claude Code at the trailing end; off with the reason in its tooltip while it can't run. The outcome shows
 *  as a toast (`useClaudeLaunched`). */
function LaunchButton({ shortcuts }: { shortcuts: MenuShortcut[] | undefined }) {
  const { data: unavailable } = useLaunchUnavailable();
  const label = "Launch Claude Code";
  return (
    <button
      type="button"
      className="icon-btn toolbar__btn toolbar__launch"
      aria-label={label}
      title={unavailable ? `${label}: ${unavailable}` : withKey(shortcuts, label, LAUNCH_COMMAND)}
      disabled={!!unavailable}
      onClick={() => void attempt(api.runCommand(LAUNCH_COMMAND), "Could not launch Claude Code")}
    >
      <SquareTerminal size={17} aria-hidden />
    </button>
  );
}

/** The project pop-up's menu, in the palette's `:` order. */
function projectMenu(projects: ProjectInfo[], open: string | null, shortcuts: MenuShortcut[] | undefined): MenuEntry[] {
  const { recent, noProject, openProject } = projectChoices(projects, open);
  const entry = ({ label, checked, run }: ProjectChoice): MenuItem => ({ text: label, checked, run });
  return [
    ...(recent.length > 0 ? [{ caption: PROJECTS_SECTION }, ...recent.map(entry), "separator" as const] : []),
    entry(noProject),
    "separator",
    { ...entry(openProject), hint: shortcutLabel(shortcuts, OPEN_PROJECT_COMMAND) },
    { text: "Switch Project…", hint: shortcutLabel(shortcuts, "page:palette.projects"), run: () => openPalette(":") },
  ];
}

function profileMenu(profiles: ProfileInfo[], open: string | undefined): MenuEntry[] {
  return profiles.map((profile) => ({
    text: profile.name,
    checked: profile.path === open,
    run: () => void leaveEditing().then((left) => left && attempt(api.selectProfile(profile.path), "Could not open the profile")),
  }));
}

const NO_PROJECT_NOTE = "Only the profile's items load";

/** The main window's toolbar (docs/ux.md → Main window). */
export function Toolbar() {
  const { data: shortcuts } = useMenuShortcuts();
  const { data: environment } = useEnvironment();
  const { data: projects } = useRecentProjects();
  const { data: profiles } = useProfiles();
  const project = environment?.project ?? null;
  const profile = environment?.profile;
  const openProjects = (e: MouseEvent<HTMLButtonElement>) =>
    openMenu(projectMenu(projects ?? [], project?.path ?? null, shortcuts), e.currentTarget, "Project");
  const openProfiles = (e: MouseEvent<HTMLButtonElement>) => openMenu(profileMenu(profiles ?? [], profile?.path), e.currentTarget, "Profile");
  const path = project?.displayPath ?? NO_PROJECT_NOTE;
  return (
    <>
      <HistoryButtons shortcuts={shortcuts} />
      <button
        type="button"
        className="toolbar__popup toolbar__project"
        aria-label="Project"
        aria-haspopup="menu"
        title={withKey(shortcuts, "Switch Project", "page:palette.projects")}
        onClick={openProjects}
      >
        <GlyphIcon icon="project" size={18} />
        <span className="toolbar__popup-label">{project?.name ?? "No Project"}</span>
        <ChevronDown size={14} aria-hidden />
      </button>
      <span className="toolbar__path" title={path} data-tauri-drag-region>
        {path}
      </span>
      <div className="toolbar__spacer" data-tauri-drag-region />
      <LaunchButton shortcuts={shortcuts} />
      <button
        type="button"
        className="toolbar__popup toolbar__profile"
        aria-label="Profile"
        aria-haspopup="menu"
        title={profile ? `Profile: ${profile.displayPath}` : undefined}
        onClick={openProfiles}
      >
        <GlyphIcon icon="user" size={14} />
        <span className="toolbar__caption">Profile</span>
        <span className="toolbar__popup-label">{profile?.name ?? "None"}</span>
        <ChevronDown size={12} aria-hidden />
      </button>
    </>
  );
}
