import { resolveSettingsTarget, searchSettings } from "@burrow/ui";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { settingsPages } from "../registry/settingsPages";
import { registerCoreSettingsPages } from "./pages";

const mocked = vi.mocked(api, true);
const search = (query: string) => searchSettings(settingsPages(), query);
const pageIds = (query: string) => [...new Set(search(query).map((match) => match.page.id))];

beforeEach(() => {
  vi.clearAllMocks();
  mocked.menuShortcuts.mockResolvedValue([]);
  mocked.logError.mockResolvedValue(undefined);
});

describe("registerCoreSettingsPages", () => {
  it("logs a failed read of the menu's shortcuts and keeps the Shortcuts page", async () => {
    mocked.menuShortcuts.mockRejectedValue({ kind: "io", message: "Permission denied", code: null });

    registerCoreSettingsPages();

    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith(expect.stringContaining("Permission denied")));
    expect(pageIds("shortcuts")).toContain("shortcuts");
  });

  it("lists the pages under App and System in order", () => {
    registerCoreSettingsPages();

    const listed = settingsPages().filter((page) => ["App", "System"].includes(page.group));
    expect(listed.map((page) => [page.group, page.title])).toEqual([
      ["App", "Claude Code"],
      ["App", "Profiles"],
      ["App", "Appearance"],
      ["App", "Shortcuts"],
      ["System", "Status"],
      ["System", "Privacy & Data"],
      ["System", "About"],
    ]);
  });

  it("gives every page but About an intro for under its title", () => {
    registerCoreSettingsPages();

    const withoutIntro = settingsPages().filter((page) => !page.intro);
    expect(withoutIntro.map((page) => page.id)).toEqual(["about"]);
  });

  it.each([
    ["Mode", "appearance"],
    ["On this Mac", "privacy"],
    ["Network", "privacy"],
    ["Log folder", "status"],
    ["Logs", "about"],
    ["Data", "about"],
  ])("finds the %s row on the %s page", (title, id) => {
    registerCoreSettingsPages();

    expect(pageIds(title)).toContain(id);
  });

  it.each([
    ["terminal", "terminal"],
    ["iterm", "terminal"],
    ["core", "core-tokens"],
    ["system prompt", "core-tokens"],
  ])("finds the Claude Code page's row for %s", (query, row) => {
    registerCoreSettingsPages();

    expect(search(query).filter((m) => m.page.id === "claude-code").map((m) => m.row?.id)).toContain(row);
  });

  it.each([
    ["Profiles", "profiles-list"],
    ["Add Folder", "add-profile"],
    ["CLAUDE_CONFIG_DIR", "profiles-list"],
  ])("finds the Profiles page's row for %s", (query, row) => {
    registerCoreSettingsPages();

    expect(search(query).filter((m) => m.page.id === "profiles").map((m) => m.row?.id)).toContain(row);
  });

  it("finds the Appearance page's Mode row by a keyword", () => {
    registerCoreSettingsPages();

    expect(search("theme").map((m) => m.row?.id)).toContain("mode");
  });

  it("finds the Status page's command row by its title", () => {
    registerCoreSettingsPages();

    expect(search("Command").filter((m) => m.page.id === "status").map((m) => m.row?.id)).toContain("cli");
  });

  it.each([
    ["network", "privacy"],
    ["socket", "status"],
    ["about-logs", "about"],
  ])("opens the page holding the row %s", (row, page) => {
    registerCoreSettingsPages();

    expect(resolveSettingsTarget(settingsPages(), row)).toEqual({ page, row });
  });

  it("opens a page by its id without a row", () => {
    registerCoreSettingsPages();

    expect(resolveSettingsTarget(settingsPages(), "about")).toEqual({ page: "about" });
  });

  it("adds the menu commands to the Shortcuts page's searchable rows", async () => {
    mocked.menuShortcuts.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", defaultKey: "Mod+Q", key: "Mod+Q" }]);

    registerCoreSettingsPages();

    const quit = () => search("quit").filter((m) => m.row?.title === "Quit");
    await vi.waitFor(() => expect(quit()).toHaveLength(1));
    expect(quit()[0].page.id).toBe("shortcuts");
    expect(quit()[0].row?.id).toBe("app:quit");
  });

  it("finds a menu command by its title, without its trailing ellipsis, but not by the name of its menu", async () => {
    mocked.menuShortcuts.mockResolvedValue([{ menu: "File", label: "Archive project…", command: "project:archive", defaultKey: null, key: null }]);

    registerCoreSettingsPages();

    const titles = (query: string) => search(query).map((m) => m.row?.title);
    await vi.waitFor(() => expect(titles("archive project")).toContain("Archive project"));
    expect(titles("file menu")).not.toContain("Archive project");
  });
});
