import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type ListRow } from "../api";
import { resetDetail, useDetail } from "../detail/state";
import { resetList, useList } from "../list/state";
import { resetStore, useStore } from "../state/store";
import { goToItem } from "../test/goTo";
import { CLAUDE_MD_ID, CLAUDE_MD_PATH, row } from "../test/listView";
import { ITEM_COMMANDS } from "./itemCommands";
import { clearCommands, getCommand, registerCommands, runPageCommand } from "./registry";

const mocked = vi.mocked(api, true);
const clipboard = () => vi.mocked(navigator.clipboard.writeText);

const withPath = () => row({ id: CLAUDE_MD_ID, path: CLAUDE_MD_PATH, name: "CLAUDE.md" });
const connector = () => row({ id: "mcp:docs", path: null, name: "docs" });
const select = (selected: ListRow | null) => resetList({ selected: selected?.id ?? null, selectedRow: selected });
const enabled = (id: string) => getCommand(id)!.when!();

beforeEach(() => {
  vi.clearAllMocks();
  clipboard().mockResolvedValue(undefined);
  clearCommands();
  registerCommands(ITEM_COMMANDS);
  resetStore();
  resetList();
  resetDetail();
});

describe("item commands", () => {
  describe("without a selected row", () => {
    it.each(["item.outline", "item.showSource", "item.revealInFinder", "item.copyPath"])("%s is disabled and does not run", (id) => {
      expect(enabled(id)).toBe(false);
      expect(runPageCommand(id)).toBe(false);
    });
  });

  describe("with a selected row that has a path", () => {
    it.each(["item.outline", "item.showSource", "item.revealInFinder", "item.copyPath"])("%s is enabled", (id) => {
      select(withPath());

      expect(enabled(id)).toBe(true);
    });
  });

  describe("with a selected row that has no path", () => {
    it.each([
      ["item.outline", true],
      ["item.showSource", true],
      ["item.revealInFinder", false],
      ["item.copyPath", false],
    ])("%s is enabled: %s", (id, expected) => {
      select(connector());

      expect(enabled(id)).toBe(expected);
    });
  });

  it("does not count a selection the list no longer shows", () => {
    resetList({ selected: "other", selectedRow: withPath() });

    expect(enabled("item.showSource")).toBe(false);
  });

  it("item.showSource switches Show Source on and off", () => {
    select(withPath());

    runPageCommand("item.showSource");
    expect(useDetail.getState().showSource).toBe(true);

    runPageCommand("item.showSource");
    expect(useDetail.getState().showSource).toBe(false);
  });

  it("item.revealInFinder asks Rust to show the selected row in Finder", () => {
    select(withPath());

    runPageCommand("item.revealInFinder");

    expect(mocked.revealInFinder).toHaveBeenCalledWith(CLAUDE_MD_ID);
  });

  describe("item.copyPath", () => {
    it("writes the path to the clipboard and says so in a toast", async () => {
      select(withPath());

      runPageCommand("item.copyPath");

      expect(clipboard()).toHaveBeenCalledWith(CLAUDE_MD_PATH);
      await vi.waitFor(() => expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["success", "Copied the path"]]));
    });

    it("shows an error toast when the clipboard refuses", async () => {
      clipboard().mockRejectedValue(new Error("denied"));
      select(withPath());

      runPageCommand("item.copyPath");

      await vi.waitFor(() => expect(useStore.getState().toasts.map((t) => [t.kind, t.message])).toEqual([["error", "Could not copy the path"]]));
    });
  });

  describe("item.showWinner", () => {
    const winner = () => goToItem({ id: "rule:style-project", places: { sources: "project", types: "rule", files: "project", item: "rule:style-project", file: null } });
    const shadowed = () => row({ id: "rule:style", path: "/Users/demo/.claude/rules/style.md", name: "style", winner: winner() });

    it("is disabled for a selected row that wins", () => {
      select(withPath());

      expect(enabled("item.showWinner")).toBe(false);
    });

    it("is disabled without a selected row", () => {
      expect(enabled("item.showWinner")).toBe(false);
      expect(runPageCommand("item.showWinner")).toBe(false);
    });

    it("is enabled for a shadowed row", () => {
      select(shadowed());

      expect(enabled("item.showWinner")).toBe(true);
    });

    it("selects the winning item", () => {
      resetList({ restored: true, selected: "rule:style", selectedRow: shadowed(), sidebar: { kind: "group", key: "user" } });

      runPageCommand("item.showWinner");

      expect(useList.getState()).toMatchObject({ selected: "rule:style-project", sidebar: { kind: "group", key: "project" } });
    });
  });

  it("item.outline asks the detail strip for the Outline each time it runs", () => {
    select(withPath());
    const before = useDetail.getState().outlineRequest;

    runPageCommand("item.outline");
    runPageCommand("item.outline");

    expect(useDetail.getState().outlineRequest).toBe(before + 2);
  });
});
