import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { listView } from "../test/listView";
import { resetList, useList } from "./state";
import { useCurrentListView } from "./useCurrentListView";

const mocked = vi.mocked(api, true);
const asked = (search: string) => expect.objectContaining({ search });

function renderCurrent() {
  const client = createQueryClient();
  const wrapper = ({ children }: { children: ReactNode }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>;
  return renderHook(() => useCurrentListView(), { wrapper });
}

beforeEach(() => {
  vi.clearAllMocks();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  mocked.listView.mockResolvedValue(listView());
  resetList({ restored: true });
});

afterEach(() => vi.useRealTimers());

describe("useCurrentListView", () => {
  it("asks for the list once the saved state is restored and returns the answer", async () => {
    const { result } = renderCurrent();

    await waitFor(() => expect(result.current?.title).toBe("All Items"));
    expect(mocked.listView).toHaveBeenCalledWith({ mode: "sources", group: null, search: "", everySessionOnly: false, sortByCost: false });
  });

  it("asks for a typed search only once typing pauses", async () => {
    const { result } = renderCurrent();
    await waitFor(() => expect(result.current).toBeDefined());

    act(() => useList.getState().setSearch("style"));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(mocked.listView).not.toHaveBeenCalledWith(asked("style"));

    await act(() => vi.advanceTimersByTimeAsync(30));
    await waitFor(() => expect(mocked.listView).toHaveBeenLastCalledWith(asked("style")));
  });

  it("asks for the unfiltered list at once when the search is cleared", async () => {
    mocked.listView.mockImplementation(async (query) => listView({ title: query.search ? "Filtered" : "All Items" }));
    const { result } = renderCurrent();
    await waitFor(() => expect(result.current?.title).toBe("All Items"));
    act(() => useList.getState().setSearch("style"));
    await act(() => vi.advanceTimersByTimeAsync(130));
    await waitFor(() => expect(result.current?.title).toBe("Filtered"));

    act(() => useList.getState().setSearch(""));

    expect(result.current?.title).toBe("All Items");
  });
});
