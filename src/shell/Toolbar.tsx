import { ChevronDown, ChevronLeft, ChevronRight, SquareTerminal } from "lucide-react";
import type { MouseEvent } from "react";
import { api, type ProfileInfo, type ProjectInfo } from "../api";
import { openMenu, useBindingLabel, type MenuEntry, type MenuItem } from "@burrow/ui";
import { leaveEditing } from "../editing/actions";
import { GlyphIcon } from "../lib/icons";
import { canGoBack, canGoForward, goBack, goForward, useHistory } from "../navigation/travel";
import { OPEN_PROJECT_COMMAND, PROJECTS_SECTION, projectChoices, type ProjectChoice } from "../palette/goTo";
import { useEnvironment, useProfiles, useRecentProjects } from "../queries/useEnvironment";
import { useLaunchUnavailable } from "../queries/useLaunch";
import { openPalette } from "../state/store";
import { attempt } from "../lib/feedback";

/** Back and Forward through the window's selections; each turns off rather than going away. */
function HistoryButtons() {
  const back = useHistory(canGoBack);
  const forward = useHistory(canGoForward);
  return (
    <div className="toolbar__history" role="group" aria-label="History">
      <button type="button" className="icon-btn toolbar__btn" aria-label="Back" title="Back" data-command="page:history.back" disabled={!back} onClick={goBack}>
        <ChevronLeft size={18} aria-hidden />
      </button>
      <button type="button" className="icon-btn toolbar__btn" aria-label="Forward" title="Forward" data-command="page:history.forward" disabled={!forward} onClick={goForward}>
        <ChevronRight size={18} aria-hidden />
      </button>
    </div>
  );
}

const LAUNCH_COMMAND = "claude:launch";

/** Launch Claude Code at the trailing end; off with the reason in its tooltip while it can't run. The outcome shows
 *  as a toast (`useClaudeLaunched`). */
function LaunchButton() {
  const { data: unavailable } = useLaunchUnavailable();
  const label = "Launch Claude Code";
  return (
    <button
      type="button"
      className="icon-btn toolbar__btn toolbar__launch"
      aria-label={label}
      title={unavailable ? `${label}: ${unavailable}` : label}
      data-command={unavailable ? undefined : LAUNCH_COMMAND}
      disabled={!!unavailable}
      onClick={() => void attempt(api.runCommand(LAUNCH_COMMAND), "Could not launch Claude Code")}
    >
      <SquareTerminal size={17} aria-hidden />
    </button>
  );
}

const SWITCH_PROJECT_COMMAND = "page:palette.projects";

/** The keys the project pop-up's menu shows beside Open Project… and Switch Project…. */
interface ProjectMenuKeys {
  open: string;
  switch: string;
}

/** The project pop-up's menu, in the palette's `:` order. */
function projectMenu(projects: ProjectInfo[], open: string | null, keys: ProjectMenuKeys): MenuEntry[] {
  const { recent, noProject, openProject } = projectChoices(projects, open);
  const entry = ({ label, checked, run }: ProjectChoice): MenuItem => ({ text: label, checked, run });
  return [
    ...(recent.length > 0 ? [{ caption: PROJECTS_SECTION }, ...recent.map(entry), "separator" as const] : []),
    entry(noProject),
    "separator",
    { ...entry(openProject), hint: keys.open || undefined },
    { text: "Switch Project…", hint: keys.switch || undefined, run: () => openPalette(":") },
  ];
}

/** The page Manage Profiles… opens (`app:settings:<page>`). */
const PROFILES_SETTINGS = "app:settings:profiles";

function profileMenu(profiles: ProfileInfo[], open: string | undefined): MenuEntry[] {
  const choices: MenuEntry[] = profiles.map((profile) => ({
    text: profile.name,
    checked: profile.path === open,
    run: () => void leaveEditing().then((left) => (left ? attempt(api.selectProfile(profile.path), "Could not open the profile") : null)),
  }));
  return [
    ...choices,
    "separator",
    { text: "Manage Profiles…", run: () => void attempt(api.runCommand(PROFILES_SETTINGS), "Could not open Settings") },
  ];
}

const NO_PROJECT_NOTE = "Only the profile's items load";

/** The main window's toolbar (docs/ux.md → Main window). */
export function Toolbar() {
  const keys = { open: useBindingLabel(OPEN_PROJECT_COMMAND), switch: useBindingLabel(SWITCH_PROJECT_COMMAND) };
  const { data: environment } = useEnvironment();
  const { data: projects } = useRecentProjects();
  const { data: profiles } = useProfiles();
  const project = environment?.project ?? null;
  const profile = environment?.profile;
  const openProjects = (e: MouseEvent<HTMLButtonElement>) =>
    openMenu(projectMenu(projects ?? [], project?.path ?? null, keys), e.currentTarget, "Project");
  const openProfiles = (e: MouseEvent<HTMLButtonElement>) => openMenu(profileMenu(profiles ?? [], profile?.path), e.currentTarget, "Profile");
  const path = project?.displayPath ?? NO_PROJECT_NOTE;
  return (
    <>
      <HistoryButtons />
      <button
        type="button"
        className="toolbar__popup toolbar__project"
        aria-label="Project"
        aria-haspopup="menu"
        title="Switch Project"
        data-command={SWITCH_PROJECT_COMMAND}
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
      <LaunchButton />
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
