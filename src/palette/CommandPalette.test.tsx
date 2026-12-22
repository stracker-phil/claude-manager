import { registerPageCommands, setUsageRecorder } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuCommand } from "../api";
import { resetList, useList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { registerSettingsPage } from "../registry/settingsPages";
import { resetStore, useStore } from "../state/store";
import { DEMO_PROJECT, environment } from "../test/environment";
import { goToItem } from "../test/goTo";
import { CommandPalette } from "./CommandPalette";

const mocked = vi.mocked(api, true);

const OTHER_PROJECT = { path: "/Users/demo/work/orchard-api", name: "orchard-api", displayPath: "~/work/orchard-api" };
const ITEMS = [
  goToItem({ recent: true }),
  goToItem({ id: "rule:style", name: "style", slug: "", detail: "Rule · User", icon: "rule", places: { sources: "user", types: "rule", files: "user", item: "rule:style", file: null } }),
];

const MENU: MenuCommand[] = [
  { menu: "File", label: "Open Folder…", command: "app:open", key: "Mod+O", enabled: true },
  { menu: "File", label: "Close Window", command: "window:close", key: "Mod+W", enabled: true },
  { menu: "View", label: "Toggle Sidebar", command: "page:view.toggleSidebar", key: "Mod+Ctrl+S", enabled: true },
];

function renderPalette() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <CommandPalette />
    </QueryClientProvider>,
  );
}

async function openPalette() {
  renderPalette();
  await screen.findByRole("option", { name: /Open Folder/ });
}

const field = () => screen.getByRole("combobox");
const selected = () => screen.getByRole("option", { selected: true });
/** Each row's text: title, note, meta (the section while searching), then its key caps. */
const rows = () => screen.getAllByRole("option").map((option) => option.textContent);
const dialogShown = () => screen.queryByRole("dialog", { name: "Command palette" }) !== null;

beforeAll(() => {
  registerSettingsPage({ id: "t-look", title: "Look", group: "App", order: -100, keywords: ["theme"], component: () => null });
  registerSettingsPage({ id: "t-data", title: "Data", group: "App", order: -90, component: () => null });
});

beforeEach(() => {
  vi.clearAllMocks();
  resetStore({ paletteOpen: true });
  resetList({ restored: true });
  mocked.menuCommands.mockResolvedValue(MENU);
  mocked.goToItems.mockResolvedValue(ITEMS);
  mocked.recentProjects.mockResolvedValue([DEMO_PROJECT, OTHER_PROJECT]);
});

describe("CommandPalette", () => {
  it("renders nothing while the palette is closed", () => {
    resetStore({ paletteOpen: false });

    renderPalette();

    expect(dialogShown()).toBe(false);
  });

  describe("while nothing is typed", () => {
    it("groups the commands under their menus, then the Settings pages", async () => {
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run: vi.fn() }]);
      await openPalette();

      expect(within(screen.getByRole("group", { name: "File" })).getAllByRole("option")).toHaveLength(2);
      expect(screen.getByRole("group", { name: "View" })).toHaveTextContent("Toggle Sidebar");
      expect(screen.getByRole("group", { name: "Settings" })).toHaveTextContent("Settings: Look");
      expect(rows()).toEqual(["Open Folder⌘O", "Close Window⌘W", "Toggle Sidebar⌃⌘S", "Settings: Look", "Settings: Data"]);
    });

    it("shows the binding of each command that has one as key caps", async () => {
      await openPalette();

      const open = within(screen.getByRole("option", { name: /Open Folder/ }));
      expect(open.getByText("⌘")).toBeInTheDocument();
      expect(open.getByText("O")).toBeInTheDocument();
      expect(screen.getByRole("option", { name: /Settings: Look/ })).toHaveTextContent(/^Settings: Look$/);
    });

    it("highlights only the first row and gives plain commands no checked state", async () => {
      await openPalette();

      expect(screen.getAllByRole("option", { selected: true })).toHaveLength(1);
      expect(screen.getByRole("option", { name: /Close Window/ })).toHaveAttribute("aria-selected", "false");
      expect(screen.getByRole("option", { name: /Close Window/ })).not.toHaveAttribute("aria-checked");
    });

    it("leaves out a page command that is not registered", async () => {
      await openPalette();

      expect(screen.queryByRole("option", { name: /Toggle Sidebar/ })).not.toBeInTheDocument();
    });

    it("selects the first row", async () => {
      await openPalette();

      expect(selected()).toHaveTextContent("Open Folder");
    });
  });

  describe("while typing", () => {
    it("lists the best matches in one Commands section with the menu of each", async () => {
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run: vi.fn() }]);
      await openPalette();

      await userEvent.type(field(), "side");

      const results = screen.getByRole("group", { name: "Commands" });
      expect(within(results).getAllByRole("option")).toHaveLength(1);
      expect(results).toHaveTextContent("Toggle Sidebar");
      expect(results).toHaveTextContent("View");
      expect(screen.queryByRole("group", { name: "File" })).not.toBeInTheDocument();
    });

    it("ranks a label starting with the text before one that only contains it", async () => {
      await openPalette();

      await userEvent.type(field(), "o");

      expect(rows()[0]).toMatch(/^Open Folder/);
    });

    it("finds a Settings page by its keyword", async () => {
      await openPalette();

      await userEvent.type(field(), "theme");

      expect(rows()).toEqual(["Settings: LookSettings"]);
    });

    it("says No results when nothing matches", async () => {
      await openPalette();

      await userEvent.type(field(), "zzzz");

      expect(screen.getByText("No results")).toBeInTheDocument();
      expect(screen.queryByRole("option")).not.toBeInTheDocument();
    });
  });

  describe("the > prefix", () => {
    it("hides the Settings rows and keeps the menu commands", async () => {
      await openPalette();

      await userEvent.type(field(), ">");

      expect(rows()).toEqual(["Open Folder⌘O", "Close Window⌘W"]);
      expect(screen.queryByRole("group", { name: "Settings" })).not.toBeInTheDocument();
    });

    it("searches only the menu commands after it", async () => {
      await openPalette();

      await userEvent.type(field(), ">look");

      expect(screen.getByText("No results")).toBeInTheDocument();
    });

    it("is typed and cleared by its footer button", async () => {
      await openPalette();
      const button = screen.getByRole("button", { name: /Commands/ });

      await userEvent.click(button);
      expect(field()).toHaveValue(">");
      expect(field()).toHaveAttribute("placeholder", "Run a menu command");
      expect(button).toHaveAttribute("aria-pressed", "true");

      await userEvent.click(button);
      expect(field()).toHaveValue("");
      expect(button).toHaveAttribute("aria-pressed", "false");
      expect(screen.getByRole("option", { name: /Settings: Look/ })).toBeInTheDocument();
    });
  });

  describe("searching everything", () => {
    it("asks for commands, settings, items and projects in its placeholder", async () => {
      await openPalette();

      expect(field()).toHaveAttribute("placeholder", "Search commands, settings, items and projects");
    });

    it("finds an item and a recent project below the commands", async () => {
      await openPalette();

      await userEvent.type(field(), "r");

      const items = await screen.findByRole("group", { name: "Items" });
      expect(within(items).getByRole("option", { name: /Release Notes/ })).toBeInTheDocument();
      const projects = await screen.findByRole("group", { name: "Projects" });
      expect(within(projects).getByRole("option", { name: /northwind-notes/ })).toBeInTheDocument();
      expect(within(projects).getByRole("option", { name: /orchard-api/ })).toBeInTheDocument();
    });

    it("leaves the project actions to the File menu", async () => {
      await openPalette();

      await userEvent.type(field(), "no project");

      await screen.findByRole("option", { name: /northwind-notes/ });
      expect(screen.queryByRole("option", { name: /No Project/ })).not.toBeInTheDocument();
    });
  });

  describe("the footer's prefix buttons", () => {
    it("offers one button per prefix with its character as a key cap, none pressed", async () => {
      await openPalette();

      const buttons = ["Commands", "Items", "Projects"].map((name) => screen.getByRole("button", { name: new RegExp(name) }));
      expect(buttons.map((button) => button.querySelector(".keycap")?.textContent)).toEqual([">", "@", ":"]);
      buttons.forEach((button) => expect(button).toHaveAttribute("aria-pressed", "false"));
    });

    it("hints at Return and Escape", async () => {
      await openPalette();

      expect(screen.getByText("↩ open")).toBeInTheDocument();
      expect(screen.getByText("esc close")).toBeInTheDocument();
    });

    it("types @ and lists the items when Items is clicked", async () => {
      await openPalette();

      await userEvent.click(screen.getByRole("button", { name: /Items/ }));

      expect(field()).toHaveValue("@");
      expect(field()).toHaveAttribute("placeholder", "Go to an item");
      expect(await screen.findByRole("group", { name: "Recently Opened" })).toHaveTextContent("Release Notes");
    });

    it("switches from one prefix to another", async () => {
      await openPalette();
      await userEvent.click(screen.getByRole("button", { name: /Items/ }));

      await userEvent.click(screen.getByRole("button", { name: /Projects/ }));

      expect(field()).toHaveValue(":");
      expect(screen.getByRole("button", { name: /Items/ })).toHaveAttribute("aria-pressed", "false");
    });
  });

  describe("Go To, the @ prefix", () => {
    beforeEach(() => resetStore({ paletteOpen: true, paletteText: "@" }));

    it("opens with @ typed, the recently opened items first", async () => {
      renderPalette();

      expect(await screen.findByRole("group", { name: "Recently Opened" })).toHaveTextContent("Release Notes");
      expect(field()).toHaveValue("@");
      expect(within(screen.getByRole("group", { name: "Items" })).getAllByRole("option")).toHaveLength(1);
    });

    it("shows an item's slug, type and source", async () => {
      renderPalette();

      const option = await screen.findByRole("option", { name: /Release Notes/ });

      expect(option).toHaveTextContent("release-notes");
      expect(option).toHaveTextContent("Skill · User");
    });

    it("selects the chosen item in the list under its group and closes", async () => {
      resetList({ restored: true, sidebar: { kind: "group", key: "project" } });
      renderPalette();

      await userEvent.type(await screen.findByRole("combobox"), "style{Enter}");

      expect(useList.getState()).toMatchObject({ selected: "rule:style", sidebar: { kind: "group", key: "user" } });
      expect(useStore.getState().paletteOpen).toBe(false);
    });

    it("says No results when no item matches", async () => {
      renderPalette();
      await screen.findByRole("option", { name: /Release Notes/ });

      await userEvent.type(field(), "zzzz");

      expect(screen.getByText("No results")).toBeInTheDocument();
    });
  });

  describe("the project switcher, the : prefix", () => {
    beforeEach(() => resetStore({ paletteOpen: true, paletteText: ":" }));

    it("lists the recent projects with the open one checked, then No Project and Open Project", async () => {
      renderPalette();

      const recent = await screen.findByRole("group", { name: "Recent Projects" });

      expect(within(recent).getAllByRole("option")).toHaveLength(2);
      expect(within(screen.getByRole("group", { name: "Project" })).getAllByRole("option").map((o) => o.textContent)).toEqual(["No Project", "Open Project"]);
      await vi.waitFor(() => expect(within(recent).getByRole("option", { name: /northwind-notes/ })).toHaveAttribute("aria-checked", "true"));
      expect(within(recent).getByRole("option", { name: /orchard-api/ })).toHaveAttribute("aria-checked", "false");
    });

    it("checks No Project once the environment has no project", async () => {
      mocked.getEnvironment.mockResolvedValue(environment({ project: null }));
      renderPalette();
      await screen.findByRole("option", { name: /northwind-notes/ });

      await vi.waitFor(() => expect(mocked.getEnvironment).toHaveBeenCalled());
      expect(await screen.findByRole("option", { name: /No Project/ })).toHaveAttribute("aria-checked", "true");
      expect(screen.getByRole("option", { name: /northwind-notes/ })).toHaveAttribute("aria-checked", "false");
    });

    it("opens the chosen project", async () => {
      renderPalette();

      await userEvent.click(await screen.findByRole("option", { name: /orchard-api/ }));

      await vi.waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(OTHER_PROJECT.path));
      expect(useStore.getState().paletteOpen).toBe(false);
    });

    it("records the choice as the switch family via the palette, never the folder", async () => {
      const recorder = vi.fn();
      setUsageRecorder(recorder);
      renderPalette();

      await userEvent.click(await screen.findByRole("option", { name: /orchard-api/ }));

      await vi.waitFor(() => expect(recorder).toHaveBeenCalledWith({ event: "command", id: "switch", via: "palette" }));
      expect(JSON.stringify(recorder.mock.calls)).not.toContain(OTHER_PROJECT.path);
      setUsageRecorder(null);
    });

    it("closes the project on No Project", async () => {
      renderPalette();
      await screen.findByRole("option", { name: /northwind-notes/ });

      await userEvent.click(screen.getByRole("option", { name: /No Project/ }));

      await vi.waitFor(() => expect(mocked.selectProject).toHaveBeenCalledWith(null));
    });

    it("runs Open Project and shows its key", async () => {
      mocked.menuCommands.mockResolvedValue([...MENU, { menu: "File", label: "Open Project…", command: "project:open", key: "Mod+Shift+O", enabled: true }]);
      renderPalette();

      await screen.findByRole("option", { name: /northwind-notes/ });
      await vi.waitFor(() => expect(screen.getByRole("option", { name: /Open Project/ })).toHaveTextContent("⇧⌘O"));
      await userEvent.click(screen.getByRole("option", { name: /Open Project/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("project:open");
    });
  });

  describe("opening it again", () => {
    it("starts over with the other prefix when it is opened with one", async () => {
      renderPalette();
      await screen.findByRole("option", { name: /Open Folder/ });
      await userEvent.type(field(), "side");

      act(() => useStore.getState().setPaletteOpen(true, "@"));

      await waitFor(() => expect(field()).toHaveValue("@"));
    });
  });

  describe("keyboard", () => {
    it("moves the selection down and up", async () => {
      await openPalette();

      await userEvent.keyboard("{ArrowDown}");
      expect(selected()).toHaveTextContent("Close Window");

      await userEvent.keyboard("{ArrowUp}");
      expect(selected()).toHaveTextContent("Open Folder");
    });

    it("wraps from the first row to the last and back", async () => {
      await openPalette();

      await userEvent.keyboard("{ArrowUp}");
      expect(selected()).toHaveTextContent("Settings: Data");

      await userEvent.keyboard("{ArrowDown}");
      expect(selected()).toHaveTextContent("Open Folder");
    });

    it("closes and runs the selected command on Enter", async () => {
      await openPalette();

      await userEvent.keyboard("{ArrowDown}{Enter}");

      expect(mocked.runCommand).toHaveBeenCalledWith("window:close");
      expect(useStore.getState().paletteOpen).toBe(false);
      expect(dialogShown()).toBe(false);
    });

    it("leaves Enter and Escape to an input method that is still composing", async () => {
      await openPalette();
      await userEvent.keyboard("{ArrowDown}");

      fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
      fireEvent.keyDown(field(), { key: "Escape", isComposing: true });

      expect(mocked.runCommand).not.toHaveBeenCalled();
      expect(dialogShown()).toBe(true);
    });

    it("runs a registered page command from its menu item", async () => {
      const run = vi.fn();
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run }]);
      await openPalette();

      await userEvent.type(field(), "sidebar{Enter}");

      expect(run).toHaveBeenCalled();
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("opens a Settings page on Enter through its app:settings command", async () => {
      await openPalette();

      await userEvent.type(field(), "theme{Enter}");

      expect(mocked.runCommand).toHaveBeenCalledWith("app:settings:t-look");
    });

    it("does nothing on Enter when there is no result", async () => {
      await openPalette();
      await userEvent.type(field(), "zzzz");

      await userEvent.keyboard("{Enter}");

      expect(mocked.runCommand).not.toHaveBeenCalled();
      expect(dialogShown()).toBe(true);
    });

    it("closes without running anything on Escape", async () => {
      await openPalette();

      await userEvent.keyboard("{Escape}");

      expect(dialogShown()).toBe(false);
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });
  });

  describe("mouse", () => {
    it("closes and runs a command that is clicked", async () => {
      await openPalette();

      await userEvent.click(screen.getByRole("option", { name: /Close Window/ }));

      expect(mocked.runCommand).toHaveBeenCalledWith("window:close");
      expect(dialogShown()).toBe(false);
    });

    it("closes when a press lands beside the panel", async () => {
      await openPalette();

      await userEvent.click(screen.getByRole("dialog", { name: "Command palette" }).parentElement!);

      expect(dialogShown()).toBe(false);
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("stays open when the palette itself is clicked", async () => {
      await openPalette();

      await userEvent.click(screen.getByText("↩ open"));

      expect(dialogShown()).toBe(true);
    });
  });
});
