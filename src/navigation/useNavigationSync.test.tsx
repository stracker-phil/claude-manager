import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList, useList } from "../list/state";
import { row } from "../test/listView";
import type { createApiMock } from "../test/apiMock";
import { resetHistory, useHistory } from "./history";
import { useNavigationSync } from "./useNavigationSync";

const mocked = vi.mocked(api, true);
const emit = (change: "selection" | "files" | "reload") => act(async () => (api as ReturnType<typeof createApiMock>).emit("environment_changed", change));
const history = () => useHistory.getState();

const open = (id: string) => act(() => useList.getState().select(row({ id })));
const advance = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

async function renderSync() {
  const view = renderHook(() => useNavigationSync());
  await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("environment_changed", expect.any(Function)));
  return view;
}

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  vi.clearAllMocks();
  resetList({ restored: true, sidebar: { kind: "group", key: "user" } });
  resetHistory();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useNavigationSync", () => {
  describe("the history", () => {
    it("takes the place the window is in as the current one", async () => {
      await renderSync();

      expect(history().current).toEqual({ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null });
    });

    it("records nothing until the saved state is restored, then the restored place", async () => {
      resetList({ restored: false });
      await renderSync();
      expect(history().current).toBeNull();

      act(() => useList.getState().restore({ sidebarHidden: false, sidebarMode: "types", sidebarSelection: { kind: "group", key: "skill" }, selected: null, everySessionOnly: false, sortByCost: false }));

      expect(history()).toMatchObject({ back: [], current: { mode: "types", sidebar: { kind: "group", key: "skill" } } });
    });

    it("puts the place before a move to another sidebar group behind", async () => {
      await renderSync();

      act(() => useList.getState().selectSidebar({ kind: "group", key: "project" }));

      expect(history().back).toEqual([{ mode: "sources", sidebar: { kind: "group", key: "user" }, selected: null }]);
      expect(history().current?.sidebar).toEqual({ kind: "group", key: "project" });
    });

    it("starts over on a selection change of the environment and keeps the history on other changes", async () => {
      await renderSync();
      act(() => useList.getState().selectSidebar({ kind: "group", key: "project" }));
      useHistory.setState({ forward: [{ mode: "sources", sidebar: { kind: "environment" }, selected: null }] });

      await emit("files");
      expect(history().back).toHaveLength(1);
      expect(history().forward).toHaveLength(1);

      await emit("selection");
      expect(history()).toMatchObject({ back: [], forward: [], current: { sidebar: { kind: "group", key: "project" } } });
    });
  });

  describe("opened items", () => {
    it("tells Rust an item was opened once it stayed selected for half a second", async () => {
      await renderSync();

      open("skill:release-notes");
      await advance(499);
      expect(mocked.noteItemOpened).not.toHaveBeenCalled();

      await advance(1);
      expect(mocked.noteItemOpened).toHaveBeenCalledWith("skill:release-notes");
    });

    it("passes over the rows that are selected for a moment", async () => {
      await renderSync();

      open("rule:style");
      await advance(300);
      open("skill:release-notes");
      await advance(500);

      expect(mocked.noteItemOpened.mock.calls).toEqual([["skill:release-notes"]]);
    });

    it("tells Rust about an item once while it stays selected", async () => {
      await renderSync();

      open("skill:release-notes");
      await advance(500);
      act(() => useList.getState().toggleSortByCost());
      await advance(2000);

      expect(mocked.noteItemOpened.mock.calls).toEqual([["skill:release-notes"]]);
    });

    it("tells Rust about the same item again after the environment's selection changed", async () => {
      await renderSync();
      open("skill:release-notes");
      await advance(500);

      await emit("selection");
      open("skill:release-notes");
      await advance(500);

      expect(mocked.noteItemOpened.mock.calls).toEqual([["skill:release-notes"], ["skill:release-notes"]]);
    });

    it("notes the item of the row, which an import row shares with its parent", async () => {
      await renderSync();

      act(() => useList.getState().select(row({ id: "import:claude-md:user:docs/style.md", places: { sources: null, types: null, files: null, item: "claude-md:user", file: null } })));
      await advance(500);

      expect(mocked.noteItemOpened).toHaveBeenCalledWith("claude-md:user");
    });

    it("tells Rust nothing for a selection with no row yet", async () => {
      await renderSync();

      act(() => useList.setState({ selected: "skill:release-notes", selectedRow: null }));
      await advance(1000);

      expect(mocked.noteItemOpened).not.toHaveBeenCalled();
    });

    it("keeps running when Rust fails to note an item", async () => {
      mocked.noteItemOpened.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      await renderSync();

      open("skill:release-notes");
      await advance(500);

      expect(history().current?.selected).toBe("skill:release-notes");
    });

    it("stops noting once unmounted", async () => {
      const { unmount } = await renderSync();
      open("skill:release-notes");

      unmount();
      await advance(1000);

      expect(mocked.noteItemOpened).not.toHaveBeenCalled();
    });
  });
});
