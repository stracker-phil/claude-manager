import { api, type GoToItem, type ProjectInfo } from "../api";
import { leaveEditing } from "../editing/actions";
import { focusList } from "../lib/focus";
import { goToItem } from "../navigation/travel";
import type { PaletteCommand } from "./commands";
import { attempt } from "../lib/feedback";

export const RECENT_ITEMS_SECTION = "Recently Opened";
export const ITEMS_SECTION = "Items";
export const PROJECTS_SECTION = "Recent Projects";
export const PROJECT_ACTIONS_SECTION = "Project";

/** Go To's rows (`@`): the items opened last under their own heading, then the rest, as Rust orders them. */
export function itemCommands(items: GoToItem[]): PaletteCommand[] {
  return items.map((item) => ({
    id: `goto:${item.id}`,
    label: item.name,
    section: item.recent ? RECENT_ITEMS_SECTION : ITEMS_SECTION,
    detail: [item.slug, item.detail].filter(Boolean).join(" "),
    glyph: item.icon,
    note: item.slug || undefined,
    meta: item.detail,
    run: () => {
      goToItem(item);
      requestAnimationFrame(focusList);
    },
  }));
}

/** A project choice, shared by the project pop-up and the palette's `:` rows. */
export interface ProjectChoice {
  id: string;
  label: string;
  /** A recent project's folder. */
  folder?: string;
  checked?: boolean;
  run: () => void;
}

export interface ProjectChoices {
  /** The recent projects with the open one checked. */
  recent: ProjectChoice[];
  noProject: ProjectChoice;
  /** Runs the `project:open` menu command. */
  openProject: ProjectChoice;
}

export const OPEN_PROJECT_COMMAND = "project:open";

export function projectChoices(projects: ProjectInfo[], open: string | null): ProjectChoices {
  const select = (path: string | null) => () =>
    void leaveEditing().then((left) => (left ? attempt(api.selectProject(path), "Could not open the project") : null));
  return {
    recent: projects.map((project) => ({
      id: `switch:${project.path}`,
      label: project.name,
      folder: project.displayPath,
      checked: project.path === open,
      run: select(project.path),
    })),
    noProject: { id: "switch:none", label: "No Project", checked: open === null, run: select(null) },
    openProject: {
      id: "switch:open",
      label: "Open Project…",
      run: () => void attempt(api.runCommand(OPEN_PROJECT_COMMAND), "Could not run “Open Project”"),
    },
  };
}

/** The project switcher's rows (`:`): the recent projects, then No Project and Open Project (with its menu key). */
export function projectCommands(
  projects: ProjectInfo[],
  open: string | null,
  openProjectKey?: string,
): { projects: PaletteCommand[]; projectActions: PaletteCommand[] } {
  const { recent, noProject, openProject } = projectChoices(projects, open);
  const action = (choice: ProjectChoice) => ({ id: choice.id, label: choice.label.replace(/…$/, ""), section: PROJECT_ACTIONS_SECTION, run: choice.run });
  return {
    projects: recent.map((choice) => ({
      id: choice.id,
      label: choice.label,
      section: PROJECTS_SECTION,
      detail: choice.folder,
      glyph: "project" as const,
      note: choice.folder,
      checked: choice.checked,
      run: choice.run,
    })),
    projectActions: [
      { ...action(noProject), glyph: "project" as const, checked: noProject.checked },
      { ...action(openProject), binding: openProjectKey },
    ],
  };
}
