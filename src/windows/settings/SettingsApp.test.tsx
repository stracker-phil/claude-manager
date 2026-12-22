import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { createQueryClient } from "../../queries/queryClient";
import { registerCoreSettingsPages } from "../../settings/pages";
import { confirm, resetConfirm, setUsageRecorder } from "@burrow/ui";
import { resetStore } from "../../state/store";
import { DEFAULT_SETTINGS, DEFAULT_TERMINALS, type createApiMock } from "../../test/apiMock";
import { SettingsApp } from "./SettingsApp";

const mocked = vi.mocked(api, true);
const emitter = () => api as ReturnType<typeof createApiMock>;
const openSettings = (page: string) => act(async () => emitter().emit("open_settings", page));
const settingsChanged = () => act(async () => emitter().emit("settings_changed", null));

async function renderSettings() {
  render(<SettingsApp client={createQueryClient()} />);
  await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("open_settings", expect.any(Function)));
}

const nav = () => screen.getByRole("navigation", { name: "Settings pages" });
const search = () => screen.getByRole("searchbox", { name: "Search Settings" });
const heading = (name: string) => screen.getByRole("heading", { level: 2, name });
const row = (anchor: string) => document.querySelector(`[data-anchor="${anchor}"]`);

beforeAll(() => {
  registerCoreSettingsPages();
});

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetConfirm();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
  mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS);
});

afterEach(() => {
  window.history.replaceState({}, "", "/");
});

describe("SettingsApp", () => {
  it("lists Claude Code, Profiles, Appearance, Shortcuts, Status, Privacy & Data then About and opens on Claude Code", async () => {
    await renderSettings();

    expect(within(nav()).getAllByRole("button").map((b) => b.textContent?.trim())).toEqual([
      "Claude Code",
      "Profiles",
      "Appearance",
      "Shortcuts",
      "Status",
      "Privacy & Data",
      "About",
    ]);
    expect(heading("Claude Code")).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: "Claude Code" })).toHaveAttribute("aria-current", "page");
  });

  it("groups the pages under the headings App and System", async () => {
    await renderSettings();

    const pagesOf = (group: string) => within(within(nav()).getByRole("group", { name: group })).getAllByRole("button").map((b) => b.textContent?.trim());
    expect(pagesOf("App")).toEqual(["Claude Code", "Profiles", "Appearance", "Shortcuts"]);
    expect(pagesOf("System")).toEqual(["Status", "Privacy & Data", "About"]);
  });

  it("shows the page's intro under its title", async () => {
    await renderSettings();
    expect(screen.getByText("How Claude Manager starts Claude Code and estimates its share.")).toBeInTheDocument();

    await userEvent.click(within(nav()).getByRole("button", { name: "Appearance" }));
    expect(screen.getByText("How every Claude Manager window looks.")).toBeInTheDocument();

    await userEvent.click(within(nav()).getByRole("button", { name: "Status" }));

    expect(screen.getByText("What this copy of Claude Manager is and where it keeps its files.")).toBeInTheDocument();
    expect(screen.queryByText("How every Claude Manager window looks.")).not.toBeInTheDocument();
  });

  it.each([
    ["Appearance", () => screen.findByRole("radiogroup", { name: "Mode" })],
    ["Shortcuts", () => screen.findByRole("searchbox", { name: "Search shortcuts" })],
    ["Status", () => screen.findByRole("region", { name: "Folders" })],
    ["Privacy & Data", () => screen.findByRole("button", { name: "Show Data Folder" })],
    ["About", () => screen.findByRole("button", { name: "Open Log Folder" })],
  ])("shows %s with its content when it is chosen in the page list", async (title, content) => {
    await renderSettings();

    await userEvent.click(within(nav()).getByRole("button", { name: title }));

    expect(heading(title)).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: title })).toHaveAttribute("aria-current", "page");
    expect(await content()).toBeInTheDocument();
  });

  describe("appearance", () => {
    const scheme = () => document.documentElement.dataset.scheme;

    beforeEach(() => {
      localStorage.clear();
      delete document.documentElement.dataset.scheme;
    });

    it.each(["light", "dark"] as const)("applies the stored %s appearance as the scheme", async (appearance) => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance });

      await renderSettings();

      await waitFor(() => expect(scheme()).toBe(appearance));
    });

    it("applies the default scheme for the stored Default appearance", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "default" });

      await renderSettings();

      await waitFor(() => expect(scheme()).toBe("default"));
    });

    it("follows macOS, light here, on Automatic", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "system" });

      await renderSettings();

      await waitFor(() => expect(scheme()).toBe("light"));
    });

    it("applies the new appearance after settings_changed", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });
      await renderSettings();
      await waitFor(() => expect(scheme()).toBe("dark"));
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "light" });

      await settingsChanged();

      await waitFor(() => expect(scheme()).toBe("light"));
    });
  });

  it("records each page shown as a settings view in the usage log", async () => {
    setUsageRecorder(mocked.usageRecord);
    await renderSettings();
    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "view", route: "settings/claude-code" });

    await userEvent.click(within(nav()).getByRole("button", { name: "About" }));
    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "view", route: "settings/about" });

    await openSettings("logs");
    expect(mocked.usageRecord).toHaveBeenCalledWith({ event: "view", route: "settings/status" });
  });

  describe("opening at a page", () => {
    it("opens at the page named in the window address", async () => {
      window.history.replaceState({}, "", "/?page=about");

      await renderSettings();

      expect(heading("About")).toBeInTheDocument();
    });

    it("opens the page holding the row named in the window address", async () => {
      window.history.replaceState({}, "", "/?page=socket");

      await renderSettings();

      expect(heading("Status")).toBeInTheDocument();
    });

    it("opens on the first page for an unknown name", async () => {
      window.history.replaceState({}, "", "/?page=nowhere");

      await renderSettings();

      expect(heading("Claude Code")).toBeInTheDocument();
    });

    it("switches pages on the open_settings event", async () => {
      await renderSettings();

      await openSettings("about");

      expect(heading("About")).toBeInTheDocument();
    });
  });

  describe("opening at a row", () => {
    it("highlights the row named in the open_settings event", async () => {
      await renderSettings();

      await openSettings("logs");

      expect(heading("Status")).toBeInTheDocument();
      await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
    });

    it("highlights the row named in the window address", async () => {
      window.history.replaceState({}, "", "/?page=about-logs");

      await renderSettings();

      expect(heading("About")).toBeInTheDocument();
      await waitFor(() => expect(row("about-logs")).toHaveAttribute("data-found"));
    });

    it("highlights the row again when the event repeats", async () => {
      await renderSettings();
      await openSettings("logs");
      await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
      row("logs")?.removeAttribute("data-found");

      await openSettings("logs");

      await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
    });
  });

  describe("search", () => {
    const hit = (name: string) => within(nav()).getByRole("button", { name });

    it("replaces the page list with one Results group while there is text", async () => {
      await renderSettings();

      await userEvent.type(search(), "log");

      expect(within(nav()).getByRole("group", { name: "Results" })).toBeInTheDocument();
      expect(within(nav()).queryByRole("group", { name: "App" })).not.toBeInTheDocument();
      expect(within(nav()).queryByRole("group", { name: "System" })).not.toBeInTheDocument();
    });

    it("lists a row hit with its page title first and the row title below, named with both", async () => {
      await renderSettings();

      await userEvent.type(search(), "log folder");

      expect(hit("Log folder, Status")).toHaveTextContent("StatusLog folder");
      expect(within(hit("Log folder, Status")).getByText("Status")).toBeInTheDocument();
      expect(within(hit("Log folder, Status")).getByText("Log folder")).toBeInTheDocument();
      expect(within(nav()).queryByRole("button", { name: "Appearance" })).not.toBeInTheDocument();
    });

    it("lists the rows of different pages that share a title", async () => {
      await renderSettings();

      await userEvent.type(search(), "version");

      expect(hit("Version, Status")).toBeInTheDocument();
      expect(hit("Version, About")).toBeInTheDocument();
    });

    it("finds a row by one of its keywords", async () => {
      await renderSettings();

      await userEvent.type(search(), "theme");

      expect(hit("Mode, Appearance")).toBeInTheDocument();
    });

    it("lists a page hit by the page title alone", async () => {
      await renderSettings();

      await userEvent.type(search(), "privacy");

      expect(hit("Privacy & Data")).toBeInTheDocument();
    });

    it("finds the pages of a group by its name", async () => {
      await renderSettings();

      await userEvent.type(search(), "system");

      const names = within(nav()).getAllByRole("button").map((b) => b.getAttribute("aria-label") ?? b.textContent?.trim());
      expect(names).toEqual(expect.arrayContaining(["Status", "Privacy & Data", "About"]));
      expect(names).not.toContain("Appearance");
    });

    it("finds Privacy & Data by its Network row", async () => {
      await renderSettings();

      await userEvent.type(search(), "network");

      expect(hit("Network, Privacy & Data")).toBeInTheDocument();
    });

    it("brings the page list back when the search is cleared", async () => {
      await renderSettings();
      await userEvent.type(search(), "log");

      await userEvent.clear(search());

      expect(within(nav()).getByRole("group", { name: "App" })).toBeInTheDocument();
      expect(within(nav()).queryByRole("group", { name: "Results" })).not.toBeInTheDocument();
    });

    it("shows No Results when nothing matches", async () => {
      await renderSettings();

      await userEvent.type(search(), "zzz");

      expect(screen.getByText("No Results")).toBeInTheDocument();
      expect(within(nav()).queryByRole("button")).not.toBeInTheDocument();
    });

    describe("opening a hit", () => {
      it("opens the hit's page and highlights its row", async () => {
        await renderSettings();
        await userEvent.type(search(), "log folder");

        await userEvent.click(hit("Log folder, Status"));

        expect(heading("Status")).toBeInTheDocument();
        await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
      });

      it("highlights the row again when the same hit is chosen again", async () => {
        await renderSettings();
        await userEvent.type(search(), "log folder");
        await userEvent.click(hit("Log folder, Status"));
        await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
        row("logs")?.removeAttribute("data-found");

        await userEvent.click(hit("Log folder, Status"));

        await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
      });

      it("highlights a group when its hit is chosen", async () => {
        await renderSettings();
        await userEvent.type(search(), "network");

        await userEvent.click(hit("Network, Privacy & Data"));

        expect(heading("Privacy & Data")).toBeInTheDocument();
        await waitFor(() => expect(row("network")).toHaveAttribute("data-found"));
      });

      it("opens the page without highlighting anything when a page hit is chosen", async () => {
        await renderSettings();
        await userEvent.type(search(), "about");

        await userEvent.click(hit("About"));

        expect(heading("About")).toBeInTheDocument();
        expect(document.querySelector("[data-found]")).toBeNull();
      });

      it("opens the first hit on Enter", async () => {
        await renderSettings();

        await userEvent.type(search(), "about{Enter}");

        expect(heading("About")).toBeInTheDocument();
      });

      it("leaves Enter to an input method that is still composing", async () => {
        await renderSettings();
        await userEvent.type(search(), "about");

        fireEvent.keyDown(search(), { key: "Enter", isComposing: true });

        expect(screen.queryByRole("heading", { name: "About" })).toBeNull();
      });

      it("opens the first hit's row on Enter", async () => {
        await renderSettings();

        await userEvent.type(search(), "log folder{Enter}");

        expect(heading("Status")).toBeInTheDocument();
        await waitFor(() => expect(row("logs")).toHaveAttribute("data-found"));
      });

      it("does nothing on Enter while the search is empty", async () => {
        await renderSettings();
        await userEvent.click(within(nav()).getByRole("button", { name: "About" }));
        await userEvent.click(search());

        await userEvent.keyboard("{Enter}");

        expect(heading("About")).toBeInTheDocument();
      });

      it("does nothing on Enter when nothing matches", async () => {
        await renderSettings();

        await userEvent.type(search(), "zzz{Enter}");

        expect(heading("Claude Code")).toBeInTheDocument();
      });
    });

    describe("with a menu command", () => {
      afterEach(() => {
        mocked.menuShortcuts.mockResolvedValue([]);
        registerCoreSettingsPages();
      });

      it("finds a menu command's row that arrives after the window rendered", async () => {
        await renderSettings();
        mocked.menuShortcuts.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", defaultKey: "Mod+Q", key: "Mod+Q" }]);
        act(() => registerCoreSettingsPages());

        await userEvent.type(search(), "quit");
        await screen.findByRole("button", { name: "Quit, Shortcuts" });
        await userEvent.click(within(nav()).getByRole("button", { name: "Quit, Shortcuts" }));

        expect(heading("Shortcuts")).toBeInTheDocument();
      });
    });
  });

  describe("keys", () => {
    it("closes the window on Escape outside the search field", async () => {
      await renderSettings();

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).toHaveBeenCalledWith("window:close");
    });

    it("keeps the window open on Escape inside the search field", async () => {
      await renderSettings();
      await userEvent.click(search());

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).not.toHaveBeenCalledWith("window:close");
    });

    it("keeps the window open on Escape while a confirmation is open", async () => {
      await renderSettings();
      act(() => void confirm({ title: "Remove it?", text: "This removes it.", action: "Remove" }));
      await screen.findByRole("alertdialog");

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).not.toHaveBeenCalledWith("window:close");
    });

    it("clears the search on the first Escape inside the search field and keeps Settings open", async () => {
      await renderSettings();
      await userEvent.type(search(), "log");

      await userEvent.keyboard("{Escape}");

      expect(search()).toHaveValue("");
      expect(mocked.runCommand).not.toHaveBeenCalledWith("window:close");
    });

    it("focuses the search field on ⌘F", async () => {
      await renderSettings();

      await userEvent.keyboard("{Meta>}f{/Meta}");

      expect(search()).toHaveFocus();
    });

    it("selects the search text on ⌘F", async () => {
      await renderSettings();
      await userEvent.type(search(), "log");
      await userEvent.click(document.body);

      await userEvent.keyboard("{Meta>}f{/Meta}");

      const field = search() as HTMLInputElement;
      expect(field).toHaveFocus();
      expect(field.selectionStart).toBe(0);
      expect(field.selectionEnd).toBe(3);
    });
  });
});
