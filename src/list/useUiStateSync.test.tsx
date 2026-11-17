import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetStore, useStore } from "../state/store";
import { DEFAULT_UI } from "../test/apiMock";
import { resetList, useList } from "./state";
import { useUiStateSync } from "./useUiStateSync";

const mocked = vi.mocked(api, true);

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  resetList();
  mocked.getUiState.mockResolvedValue(DEFAULT_UI);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useUiStateSync", () => {
  describe("restoring", () => {
    it("restores the saved mode, selection, filters and sidebar visibility", async () => {
      mocked.getUiState.mockResolvedValue({
        sidebarHidden: true,
        sidebarMode: "types",
        sidebarSelection: { kind: "group", key: "skill" },
        selected: "skill:a",
        everySessionOnly: true,
        sortByCost: false,
      });

      renderHook(() => useUiStateSync());

      await waitFor(() => expect(useList.getState().restored).toBe(true));
      expect(useList.getState()).toMatchObject({ mode: "types", sidebar: { kind: "group", key: "skill" }, selected: "skill:a", everySessionOnly: true });
      expect(useStore.getState().sidebarHidden).toBe(true);
    });

    it("starts with the defaults when the saved state cannot be read", async () => {
      mocked.getUiState.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

      renderHook(() => useUiStateSync());

      await waitFor(() => expect(useList.getState().restored).toBe(true));
      expect(useList.getState().mode).toBe("sources");
    });
  });

  describe("saving", () => {
    it("saves a change once the delay has passed", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderHook(() => useUiStateSync());
      await waitFor(() => expect(useList.getState().restored).toBe(true));

      act(() => useList.getState().toggleSortByCost());
      await act(() => vi.advanceTimersByTimeAsync(500));

      expect(mocked.saveUiState).toHaveBeenLastCalledWith({ ...DEFAULT_UI, sortByCost: true });
    });

    it("saves a change of the sidebar's visibility", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderHook(() => useUiStateSync());
      await waitFor(() => expect(useList.getState().restored).toBe(true));

      act(() => useStore.getState().toggleSidebar());
      await act(() => vi.advanceTimersByTimeAsync(500));

      expect(mocked.saveUiState).toHaveBeenLastCalledWith({ ...DEFAULT_UI, sidebarHidden: true });
    });

    it("saves only the last of several quick changes", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderHook(() => useUiStateSync());
      await waitFor(() => expect(useList.getState().restored).toBe(true));

      act(() => useList.getState().selectSidebar({ kind: "group", key: "user" }));
      await act(() => vi.advanceTimersByTimeAsync(100));
      act(() => useList.getState().selectSidebar({ kind: "group", key: "project" }));
      await act(() => vi.advanceTimersByTimeAsync(500));

      expect(mocked.saveUiState).toHaveBeenCalledTimes(1);
      expect(mocked.saveUiState).toHaveBeenCalledWith({ ...DEFAULT_UI, sidebarSelection: { kind: "group", key: "project" } });
    });

    it("saves nothing for a change the file does not keep", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      renderHook(() => useUiStateSync());
      await waitFor(() => expect(useList.getState().restored).toBe(true));

      act(() => useList.getState().setSearch("style"));
      await act(() => vi.advanceTimersByTimeAsync(500));

      expect(mocked.saveUiState).not.toHaveBeenCalled();
    });

    it("saves nothing before the saved state has been read", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      mocked.getUiState.mockReturnValue(new Promise(() => {}));
      renderHook(() => useUiStateSync());

      act(() => useList.getState().toggleSortByCost());
      await act(() => vi.advanceTimersByTimeAsync(500));

      expect(mocked.saveUiState).not.toHaveBeenCalled();
    });
  });
});
