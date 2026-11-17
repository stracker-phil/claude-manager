import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { PANE_LAYOUT } from "../test/apiMock";
import { usePaneLayout } from "./usePaneLayout";

const mocked = vi.mocked(api, true);

async function renderLoaded() {
  const hook = renderHook(() => usePaneLayout());
  await waitFor(() => expect(hook.result.current.widths).not.toBeNull());
  return hook;
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.paneLayout.mockResolvedValue(PANE_LAYOUT);
  mocked.setPaneWidths.mockImplementation(async (widths) => ({ ...PANE_LAYOUT, widths }));
});

describe("usePaneLayout", () => {
  it("has no widths until Rust has answered, then the saved ones", async () => {
    const { result } = renderHook(() => usePaneLayout());
    expect(result.current.widths).toBeNull();

    await waitFor(() => expect(result.current.widths).toEqual({ sidebar: 248, list: 420 }));
    expect(result.current.layout).toEqual(PANE_LAYOUT);
  });

  it("keeps no widths when Rust cannot read them", async () => {
    mocked.paneLayout.mockRejectedValue({ kind: "io", message: "Disk full", code: null });

    const { result } = renderHook(() => usePaneLayout());

    await act(async () => {});
    expect(result.current.widths).toBeNull();
  });

  it("shows a resized width without saving it", async () => {
    const { result } = await renderLoaded();

    act(() => result.current.resize({ list: 500 }));

    expect(result.current.widths).toEqual({ sidebar: 248, list: 500 });
    expect(mocked.setPaneWidths).not.toHaveBeenCalled();
  });

  it("saves both widths with the committed one changed and takes what Rust kept", async () => {
    mocked.setPaneWidths.mockResolvedValue({ ...PANE_LAYOUT, widths: { sidebar: 248, list: 640 } });
    const { result } = await renderLoaded();

    act(() => result.current.commit({ list: 900 }));

    expect(mocked.setPaneWidths).toHaveBeenCalledWith({ sidebar: 248, list: 900 });
    await waitFor(() => expect(result.current.widths).toEqual({ sidebar: 248, list: 640 }));
  });

  it("commits on top of the widths dragged so far", async () => {
    const { result } = await renderLoaded();
    act(() => result.current.resize({ sidebar: 300 }));

    act(() => result.current.commit({ list: 500 }));

    expect(mocked.setPaneWidths).toHaveBeenCalledWith({ sidebar: 300, list: 500 });
  });

  it("goes back to the saved widths when saving fails", async () => {
    mocked.setPaneWidths.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    const { result } = await renderLoaded();

    act(() => result.current.commit({ list: 500 }));

    await waitFor(() => expect(result.current.widths).toEqual({ sidebar: 248, list: 420 }));
  });
});
