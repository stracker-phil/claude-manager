import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Info } from "lucide-react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuCommand } from "../api";
import { clearCommands, registerCommands } from "../commands/registry";
import { createQueryClient } from "../queries/queryClient";
import { registerSettingsPage } from "../registry/settingsPages";
import { resetStore, useStore } from "../state/store";
import { CommandPalette } from "./CommandPalette";

const mocked = vi.mocked(api, true);

const MENU: MenuCommand[] = [
  { menu: "File", label: "Open Folder…", command: "app:open", key: "Mod+O" },
  { menu: "File", label: "Close Window", command: "window:close", key: "Mod+W" },
  { menu: "View", label: "Toggle Sidebar", command: "page:view.toggleSidebar", key: "Mod+Ctrl+S" },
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
/** Each row's text: label, then its menu while searching, then its key. */
const rows = () => screen.getAllByRole("option").map((option) => option.textContent);
const dialogShown = () => screen.queryByRole("dialog", { name: "Command palette" }) !== null;

beforeAll(() => {
  registerSettingsPage({ id: "t-look", title: "Look", group: "App", icon: Info, order: -100, keywords: ["theme"], component: () => null });
  registerSettingsPage({ id: "t-data", title: "Data", group: "App", icon: Info, order: -90, component: () => null });
});

beforeEach(() => {
  vi.clearAllMocks();
  resetStore({ paletteOpen: true });
  clearCommands();
  mocked.menuCommands.mockResolvedValue(MENU);
});

describe("CommandPalette", () => {
  it("renders nothing while the palette is closed", () => {
    resetStore({ paletteOpen: false });

    renderPalette();

    expect(dialogShown()).toBe(false);
  });

  describe("while nothing is typed", () => {
    it("groups the commands under their menus, then the Settings pages", async () => {
      registerCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run: vi.fn() }]);
      await openPalette();

      expect(within(screen.getByRole("region", { name: "File" })).getAllByRole("option")).toHaveLength(2);
      expect(screen.getByRole("region", { name: "View" })).toHaveTextContent("Toggle Sidebar");
      expect(screen.getByRole("region", { name: "Settings" })).toHaveTextContent("Settings: Look");
      expect(rows()).toEqual(["Open Folder⌘O", "Close Window⌘W", "Toggle Sidebar⌃⌘S", "Settings: Look", "Settings: Data"]);
    });

    it("shows the key of each command that has one", async () => {
      await openPalette();

      expect(screen.getByRole("option", { name: /Open Folder/ })).toHaveTextContent("⌘O");
      expect(screen.getByRole("option", { name: /Settings: Look/ })).toHaveTextContent(/^Settings: Look$/);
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
      registerCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run: vi.fn() }]);
      await openPalette();

      await userEvent.type(field(), "side");

      const results = screen.getByRole("region", { name: "Commands" });
      expect(within(results).getAllByRole("option")).toHaveLength(1);
      expect(results).toHaveTextContent("Toggle Sidebar");
      expect(results).toHaveTextContent("View");
      expect(screen.queryByRole("region", { name: "File" })).not.toBeInTheDocument();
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
      expect(screen.queryByRole("region", { name: "Settings" })).not.toBeInTheDocument();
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

    it("runs a registered page command from its menu item", async () => {
      const run = vi.fn();
      registerCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run }]);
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

    it("closes when the dimmed window around the palette is clicked", async () => {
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
