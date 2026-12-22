import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import type { createApiMock } from "../test/apiMock";
import { useApiEvent } from "./useApiEvent";

const mocked = vi.mocked(api, true);
const emit = (id: string) => act(async () => (api as ReturnType<typeof createApiMock>).emit("page_command", id));

const renderListener = (handler: (id: string) => void) =>
  renderHook(({ onEvent }) => useApiEvent("page_command", onEvent), { initialProps: { onEvent: handler } });

beforeEach(() => {
  vi.clearAllMocks();
});

describe("useApiEvent", () => {
  it("hands each event to the latest handler", async () => {
    const first = vi.fn();
    const latest = vi.fn();
    const { rerender } = renderListener(first);
    rerender({ onEvent: latest });

    await emit("item.edit");

    expect(latest).toHaveBeenCalledWith("item.edit");
    expect(first).not.toHaveBeenCalled();
  });

  it("stops listening on unmount", async () => {
    const handler = vi.fn();
    const { unmount } = renderListener(handler);

    unmount();
    await emit("item.edit");

    expect(handler).not.toHaveBeenCalled();
  });

  it("ends a subscription that was still being set up at unmount", async () => {
    const stop = vi.fn();
    let finishSubscribing = () => {};
    mocked.on.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finishSubscribing = () => resolve(stop);
        }),
    );
    const { unmount } = renderListener(vi.fn());

    unmount();
    await act(async () => finishSubscribing());

    expect(stop).toHaveBeenCalled();
  });
});
