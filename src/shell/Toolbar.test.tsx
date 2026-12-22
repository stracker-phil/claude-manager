import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { ConfirmHost, MenuHost, registerPageCommands, setMenuKeys, shownToasts, withKey } from "@burrow/ui";
import { NAVIGATION_COMMANDS } from "../commands/navigationCommands";
import { resetEditor } from "../editing/state";
import { resetList, useList } from "../list/state";
import { resetHistory, useHistory } from "../navigation/travel";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { editForm, skillDraft } from "../test/editing";
import { DEMO_PROFILE, DEMO_PROJECT, environment } from "../test/environment";
import { Toolbar } from "./Toolbar";

const mocked = vi.mocked(api, true);

const OTHER_PROJECT = { path: "/Users/demo/work/orchard-api", name: "orchard-api", displayPath: "~/work/orchard-api" };
const OTHER_PROFILE = { path: "/Users/demo/.claude-work", name: "Work", displayPath: "~/.claude-work", isDefault: false };

const tooltip = (el: HTMLElement) => withKey(el.getAttribute("title") ?? "", el.getAttribute("data-command") ?? "");

function renderToolbar() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Toolbar />
      <MenuHost />
      <ConfirmHost />
    </QueryClientProvider>,
  );
}

function startDirtyEdit() {
  const form = editForm();
  resetEditor({ form, draft: skillDraft({}, "Changed body.") });
}

const back = () => screen.getByRole("button", { name: "Back" });
const forward = () => screen.getByRole("button", { name: "Forward" });
const projectButton = () => screen.getByRole("button", { name: "Project" });

async function openProjectMenu() {
  renderToolbar();
  await screen.findByText(DEMO_PROJECT.name);
  await waitFor(() => expect(mocked.recentProjects).toHaveBeenCalled());
  await userEvent.click(projectButton());
  return screen.getByRole("menu", { name: "Project" });
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetList({ restored: true });
  resetHistory();
  resetEditor();
  mocked.getEnvironment.mockResolvedValue(environment());
  mocked.recentProjects.mockResolvedValue([DEMO_PROJECT, OTHER_PROJECT]);
  mocked.listProfiles.mockResolvedValue([DEMO_PROFILE, OTHER_PROFILE]);
  mocked.launchUnavailable.mockResolvedValue(null);
  mocked.runCommand.mockResolvedValue(undefined);
});

const launchButton = () => screen.getByRole("button", { name: "Launch Claude Code" });

describe("Toolbar", () => {
  describe("Back and Forward", () => {
    it("are disabled until the history has places behind and ahead", () => {
      renderToolbar();

      expect(back()).toBeDisabled();
      expect(forward()).toBeDisabled();
    });

    it("enable as the history gets places", () => {
      renderToolbar();

      act(() => useHistory.setState({ back: [{ mode: "sources", sidebar: { kind: "environment" }, selected: null }] }));

      expect(back()).toBeEnabled();
      expect(forward()).toBeDisabled();
    });

    it("go back to the place before and forward again on click", async () => {
      registerPageCommands(NAVIGATION_COMMANDS);
      const before = { mode: "types", sidebar: { kind: "group", key: "skill" }, selected: null } as const;
      const now = { mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null } as const;
      resetList({ restored: true, ...now });
      useHistory.setState({ back: [before], current: now, forward: [], visitedAt: 0 }, true);
      renderToolbar();

      await userEvent.click(back());
      expect(useList.getState().mode).toBe("types");
      expect(forward()).toBeEnabled();
      expect(back()).toBeDisabled();

      await userEvent.click(forward());
      expect(useList.getState().mode).toBe("sources");
    });

    it("name their page command, so the tooltip ends with the key of its menu item", () => {
      registerPageCommands(NAVIGATION_COMMANDS);
      renderToolbar();
      act(() => setMenuKeys({ "page:history.back": "Mod+[", "page:history.forward": "Mod+]" }));

      expect(back()).toHaveAttribute("data-command", "history.back");
      expect(forward()).toHaveAttribute("data-command", "history.forward");
      expect(tooltip(back())).toBe("Back (⌘[)");
      expect(tooltip(forward())).toBe("Forward (⌘])");
    });

    it("show just their name in the tooltip while no key is known", () => {
      renderToolbar();

      expect(back()).toHaveAttribute("title", "Back");
      expect(tooltip(back())).toBe("Back");
    });
  });

  describe("the project button", () => {
    it("shows the open project's name with its path beside it", async () => {
      renderToolbar();

      expect(await screen.findByText("northwind-notes")).toBeInTheDocument();
      expect(projectButton()).toHaveTextContent("northwind-notes");
      expect(screen.getByText("~/work/northwind-notes")).toBeInTheDocument();
    });

    it("shows No Project and that only the profile's items load when none is open", async () => {
      mocked.getEnvironment.mockResolvedValue(environment({ project: null }));

      renderToolbar();

      expect(await screen.findByText("Only the profile's items load")).toBeInTheDocument();
      expect(projectButton()).toHaveTextContent("No Project");
    });

    it("shows Switch Project with its key in the tooltip", () => {
      renderToolbar();
      act(() => setMenuKeys({ "page:palette.projects": "Mod+Ctrl+P" }));

      expect(projectButton()).toHaveAttribute("data-command", "page:palette.projects");
      expect(tooltip(projectButton())).toBe("Switch Project (⌃⌘P)");
    });

    it("shows just Switch Project in the tooltip while no key is known", () => {
      renderToolbar();

      expect(projectButton()).toHaveAttribute("title", "Switch Project");
      expect(tooltip(projectButton())).toBe("Switch Project");
    });

    it("lists the recent projects with the open one checked, then No Project, Open Project and Switch Project", async () => {
      renderToolbar();
      act(() => setMenuKeys({ "project:open": "Mod+O", "page:palette.projects": "Mod+Ctrl+P" }));
      await screen.findByText(DEMO_PROJECT.name);
      await userEvent.click(projectButton());
      const menu = screen.getByRole("menu", { name: "Project" });

      expect(within(menu).getAllByRole("menuitemradio").map((item) => [item.textContent, item.getAttribute("aria-checked")])).toEqual([
        ["northwind-notes", "true"],
        ["orchard-api", "false"],
        ["No Project", "false"],
      ]);
      expect(within(menu).getByRole("menuitem", { name: /Open Project…/ })).toHaveTextContent("⌘O");
      expect(within(menu).getByRole("menuitem", { name: /Switch Project…/ })).toHaveTextContent("⌃⌘P");
    });

    it("leaves out the recent projects section when there are none", async () => {
      mocked.recentProjects.mockResolvedValue([]);

      const menu = await openProjectMenu();

      expect(within(menu).queryByRole("group", { name: "Recent Projects" })).not.toBeInTheDocument();
      expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Open Project…", "Switch Project…"]);
      expect(within(menu).queryByRole("menuitemradio", { name: "northwind-notes" })).not.toBeInTheDocument();
    });

    it("opens the project that is chosen", async () => {
      const menu = await openProjectMenu();

      await userEvent.click(within(menu).getByRole("menuitemradio", { name: "orchard-api" }));

      await waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(OTHER_PROJECT.path));
    });

    it("closes the project on No Project", async () => {
      const menu = await openProjectMenu();

      await userEvent.click(within(menu).getByRole("menuitemradio", { name: "No Project" }));

      await waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(null));
    });

    describe("while an edit has unsaved changes", () => {
      it("asks first and opens the project once the changes are discarded", async () => {
        startDirtyEdit();
        const menu = await openProjectMenu();

        await userEvent.click(within(menu).getByRole("menuitemradio", { name: "orchard-api" }));
        const sheet = await screen.findByRole("alertdialog", { name: "Discard your changes?" });
        expect(mocked.selectProject).not.toHaveBeenCalled();
        await userEvent.click(within(sheet).getByRole("button", { name: "Discard" }));

        await waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(OTHER_PROJECT.path));
      });

      it("keeps the project when the owner cancels", async () => {
        startDirtyEdit();
        const menu = await openProjectMenu();

        await userEvent.click(within(menu).getByRole("menuitemradio", { name: "No Project" }));
        await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

        expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
        expect(mocked.selectProject).not.toHaveBeenCalled();
      });
    });

    it("runs Open Project on the Rust bus", async () => {
      const menu = await openProjectMenu();

      await userEvent.click(within(menu).getByRole("menuitem", { name: /Open Project…/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("project:open");
    });

    it("opens the palette at the projects on Switch Project", async () => {
      const menu = await openProjectMenu();

      await userEvent.click(within(menu).getByRole("menuitem", { name: /Switch Project…/ }));

      expect(useStore.getState()).toMatchObject({ paletteOpen: true, paletteText: ":" });
    });

    it("shows an error toast when the project cannot be opened", async () => {
      mocked.selectProject.mockRejectedValue({ kind: "io", message: "No such folder", code: null });
      const menu = await openProjectMenu();

      await userEvent.click(within(menu).getByRole("menuitemradio", { name: "orchard-api" }));

      await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open the project: No such folder" }]));
    });
  });

  describe("the launch button", () => {
    it("is enabled with its key in the tooltip while Claude Code can run", async () => {
      renderToolbar();
      act(() => setMenuKeys({ "claude:launch": "Mod+Shift+L" }));
      await waitFor(() => expect(mocked.launchUnavailable).toHaveBeenCalled());

      expect(launchButton()).toBeEnabled();
      expect(launchButton()).toHaveAttribute("data-command", "claude:launch");
      expect(tooltip(launchButton())).toBe("Launch Claude Code (⇧⌘L)");
    });

    it("shows just its name in the tooltip while no key is known", async () => {
      renderToolbar();
      await waitFor(() => expect(mocked.launchUnavailable).toHaveBeenCalled());

      expect(launchButton()).toHaveAttribute("title", "Launch Claude Code");
      expect(tooltip(launchButton())).toBe("Launch Claude Code");
    });

    it("is off with the reason in its tooltip while Claude Code can't run", async () => {
      mocked.launchUnavailable.mockResolvedValue("Claude Code isn't installed");

      renderToolbar();

      await waitFor(() => expect(launchButton()).toBeDisabled());
      expect(launchButton()).toHaveAttribute("title", "Launch Claude Code: Claude Code isn't installed");
      expect(launchButton()).not.toHaveAttribute("data-command");
    });

    it("runs Launch Claude Code on the Rust bus when clicked", async () => {
      renderToolbar();
      await waitFor(() => expect(mocked.launchUnavailable).toHaveBeenCalled());

      await userEvent.click(launchButton());

      expect(mocked.runCommand).toHaveBeenCalledWith("claude:launch");
    });

    it("shows an error toast when the command fails", async () => {
      mocked.runCommand.mockRejectedValue({ kind: "internal", message: "Bus closed", code: null });
      renderToolbar();
      await waitFor(() => expect(mocked.launchUnavailable).toHaveBeenCalled());

      await userEvent.click(launchButton());

      await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not launch Claude Code: Bus closed" }]));
    });
  });

  describe("the profile button", () => {
    it("shows the Profile caption and the open profile's name", async () => {
      renderToolbar();

      await waitFor(() => expect(screen.getByRole("button", { name: "Profile" })).toHaveTextContent("ProfileDefault"));
    });

    it("comes after the launch button", () => {
      renderToolbar();

      const order = launchButton().compareDocumentPosition(screen.getByRole("button", { name: "Profile" }));
      expect(order & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("lists the profiles with the open one checked and opens the one that is chosen", async () => {
      renderToolbar();
      await waitFor(() => expect(screen.getByRole("button", { name: "Profile" })).toHaveTextContent("Default"));
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());

      await userEvent.click(screen.getByRole("button", { name: "Profile" }));
      const menu = await screen.findByRole("menu", { name: "Profile" });
      expect(within(menu).getByRole("menuitemradio", { name: "Default" })).toHaveAttribute("aria-checked", "true");
      expect(within(menu).getByRole("menuitemradio", { name: "Work" })).toHaveAttribute("aria-checked", "false");

      await userEvent.click(within(menu).getByRole("menuitemradio", { name: "Work" }));

      await waitFor(() => expect(mocked.selectProfile).toHaveBeenCalledWith(OTHER_PROFILE.path));
    });

    it("ends the menu with Manage Profiles… after a separator", async () => {
      renderToolbar();
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());

      await userEvent.click(screen.getByRole("button", { name: "Profile" }));
      const menu = await screen.findByRole("menu", { name: "Profile" });

      const radios = within(menu).getAllByRole("menuitemradio");
      const [separator] = within(menu).getAllByRole("separator");
      const manage = within(menu).getByRole("menuitem", { name: "Manage Profiles…" });
      expect(radios).toHaveLength(2);
      expect(within(menu).getAllByRole("separator")).toHaveLength(1);
      expect(radios[1].compareDocumentPosition(separator) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(separator.compareDocumentPosition(manage) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("opens Settings at the Profiles page on Manage Profiles…", async () => {
      renderToolbar();
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());
      await userEvent.click(screen.getByRole("button", { name: "Profile" }));

      await userEvent.click(within(await screen.findByRole("menu", { name: "Profile" })).getByRole("menuitem", { name: "Manage Profiles…" }));

      expect(mocked.runCommand).toHaveBeenCalledWith("app:settings:profiles");
    });

    it("offers Manage Profiles… while no profile is known", async () => {
      mocked.listProfiles.mockResolvedValue([]);
      renderToolbar();
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());

      await userEvent.click(screen.getByRole("button", { name: "Profile" }));

      expect(within(await screen.findByRole("menu", { name: "Profile" })).getByRole("menuitem", { name: "Manage Profiles…" })).toBeInTheDocument();
    });

    it("shows an error toast when Settings cannot be opened", async () => {
      mocked.runCommand.mockRejectedValue({ kind: "internal", message: "Bus closed", code: null });
      renderToolbar();
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());
      await userEvent.click(screen.getByRole("button", { name: "Profile" }));

      await userEvent.click(within(await screen.findByRole("menu", { name: "Profile" })).getByRole("menuitem", { name: "Manage Profiles…" }));

      await waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open Settings: Bus closed" }]));
    });

    it("asks before leaving unsaved changes and opens the profile once they are discarded", async () => {
      startDirtyEdit();
      renderToolbar();
      await waitFor(() => expect(mocked.listProfiles).toHaveBeenCalled());
      await userEvent.click(screen.getByRole("button", { name: "Profile" }));

      await userEvent.click(within(await screen.findByRole("menu", { name: "Profile" })).getByRole("menuitemradio", { name: "Work" }));
      const sheet = await screen.findByRole("alertdialog", { name: "Discard your changes?" });
      expect(mocked.selectProfile).not.toHaveBeenCalled();
      await userEvent.click(within(sheet).getByRole("button", { name: "Discard" }));

      await waitFor(() => expect(mocked.selectProfile).toHaveBeenCalledWith(OTHER_PROFILE.path));
    });
  });
});
