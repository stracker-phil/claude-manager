import { registerPageCommands, shownToasts, useOverlay } from "@burrow/ui";
import { renderHook } from "@testing-library/react";
import { Info } from "lucide-react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuCommand } from "../api";
import { registerSettingsPage, type SettingsPage } from "../registry/settingsPages";
import { resetStore } from "../state/store";
import { collectCommands, SETTINGS_SECTION } from "./commands";

const mocked = vi.mocked(api, true);

const item = (patch: Partial<MenuCommand> = {}): MenuCommand => ({ menu: "File", label: "Open Folder", command: "app:open", key: null, ...patch });
const menuRows = (menu: MenuCommand[]) => collectCommands(menu).filter((c) => !c.settings);
const settingsRows = () => collectCommands([]).filter((c) => c.settings);

const page = (patch: Partial<SettingsPage> & Pick<SettingsPage, "id" | "title">): SettingsPage => ({
  group: "App",
  icon: Info,
  order: 0,
  component: () => null,
  ...patch,
});

beforeAll(() => {
  registerSettingsPage(page({ id: "t-plain", title: "Plain", order: -100 }));
  registerSettingsPage(
    page({
      id: "t-rich",
      title: "Rich",
      order: -90,
      keywords: ["look", "feel"],
      rows: [
        { id: "t-mode", title: "Mode" },
        { id: "t-tint", title: "Tint" },
      ],
    }),
  );
  registerSettingsPage(
    page({
      id: "shortcuts",
      title: "Shortcuts",
      order: -80,
      keywords: ["keys"],
      rows: [{ id: "shortcut:app:quit", title: "Quit" }],
    }),
  );
});

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("collectCommands", () => {
  describe("menu items", () => {
    it("lists an item under its menu with its label and key", () => {
      expect(menuRows([item({ key: "Mod+O" })])).toMatchObject([{ id: "app:open", label: "Open Folder", section: "File", binding: "Mod+O" }]);
    });

    it("has no binding for an item without a key", () => {
      expect(menuRows([item({ key: null })])[0].binding).toBeUndefined();
    });

    it("drops the trailing ellipsis from the label", () => {
      expect(menuRows([item({ label: "Open Folder…" })])[0].label).toBe("Open Folder");
    });

    it.each([true, false, undefined])("carries the item's checked state %s into its row", (checked) => {
      const row = menuRows([item({ menu: "Preview", label: "Include User", command: "preview:include:user", checked })])[0];

      expect(row.checked).toBe(checked);
    });

    it("runs an item on the Rust bus by its command id", () => {
      menuRows([item()])[0].run();

      expect(mocked.runCommand).toHaveBeenCalledWith("app:open");
    });

    it("shows an error toast naming the item when the bus refuses it", async () => {
      mocked.runCommand.mockRejectedValue({ kind: "io", message: "No window", code: null });

      menuRows([item({ label: "Open Folder…" })])[0].run();

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not run “Open Folder”: No window" }]));
    });
  });

  describe("page: items", () => {
    const toggle = item({ menu: "View", label: "Toggle Sidebar", command: "page:view.toggleSidebar" });

    it("runs the page command instead of asking Rust", () => {
      const run = vi.fn();
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run }]);

      menuRows([toggle])[0].run();

      expect(run).toHaveBeenCalled();
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("runs even though the palette's own sheet is open", () => {
      const run = vi.fn();
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run }]);
      const rows = menuRows([toggle]);
      renderHook(() => useOverlay("sheet"));

      rows[0].run();

      expect(run).toHaveBeenCalled();
    });

    it("is listed under its menu like any other item", () => {
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", run: vi.fn() }]);

      expect(menuRows([toggle])).toMatchObject([{ label: "Toggle Sidebar", section: "View" }]);
    });

    it("drops the trailing ellipsis from the label", () => {
      registerPageCommands([{ id: "palette.open", title: "Command Palette", run: vi.fn() }]);

      expect(menuRows([item({ label: "Command Palette…", command: "page:palette.open" })])[0].label).toBe("Command Palette");
    });

    it("is left out when no such command is registered", () => {
      expect(menuRows([toggle])).toEqual([]);
    });

    it("is left out while the command is disabled", () => {
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", when: () => false, run: vi.fn() }]);

      expect(menuRows([toggle])).toEqual([]);
    });

    it("keeps the other items when one is left out", () => {
      expect(menuRows([toggle, item()]).map((c) => c.id)).toEqual(["app:open"]);
    });
  });

  describe("Settings pages", () => {
    it("comes after the menu items, one row per page, in page order", () => {
      const all = collectCommands([item()]);

      expect(all[0].id).toBe("app:open");
      expect(settingsRows().map((c) => c.id)).toEqual(["app:settings:t-plain", "app:settings:t-rich", "app:settings:shortcuts"]);
    });

    it("labels a row with its page title in the Settings section", () => {
      expect(settingsRows()[0]).toMatchObject({ label: "Settings: Plain", section: SETTINGS_SECTION, settings: true });
    });

    it("runs the page's Settings command on the Rust bus", () => {
      settingsRows().find((c) => c.id === "app:settings:t-rich")?.run();

      expect(mocked.runCommand).toHaveBeenCalledWith("app:settings:t-rich");
    });

    it("shows an error toast when Settings cannot be opened", async () => {
      mocked.runCommand.mockRejectedValue({ kind: "internal", message: "No window", code: null });

      settingsRows()[0].run();

      await vi.waitFor(() => expect(shownToasts()).toMatchObject([{ kind: "error", message: "Could not open Settings: No window" }]));
    });

    it("has no detail for a page without keywords or rows", () => {
      expect(settingsRows()[0].detail).toBeUndefined();
    });

    it("searches a page by its keywords and the titles of its rows", () => {
      expect(settingsRows().find((c) => c.id === "app:settings:t-rich")?.detail).toBe("look, feel, Mode, Tint");
    });

    it("searches the Shortcuts page by its keywords but not by the rows, which the palette lists itself", () => {
      expect(settingsRows().find((c) => c.id === "app:settings:shortcuts")?.detail).toBe("keys");
    });
  });
});
