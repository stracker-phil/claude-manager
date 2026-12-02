import { renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type LaunchEvent } from "../api";
import type { createApiMock } from "../test/apiMock";
import { useLaunchEvents } from "./useLaunchEvents";

const mocked = vi.mocked(api, true) as ReturnType<typeof createApiMock> & ReturnType<typeof vi.mocked<typeof api>>;

const activate: LaunchEvent = { type: "activate" };

/** Makes the next `api.on` resolve only when `register()` is called. */
function holdRegistration() {
  const original = mocked.on.getMockImplementation()!;
  let register = () => {};
  mocked.on.mockImplementationOnce(async (...args: Parameters<typeof api.on>) => {
    await new Promise<void>((resolve) => (register = resolve));
    return original(...args);
  });
  return { register: () => register() };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.launchListen.mockResolvedValue(undefined);
});

describe("useLaunchEvents", () => {
  it("hands each launch event to the callback", async () => {
    const onEvent = vi.fn();
    renderHook(() => useLaunchEvents(onEvent));
    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());

    mocked.emit("launch", activate);

    expect(onEvent).toHaveBeenCalledWith(activate);
  });

  it("calls launchListen only after the listener is registered", async () => {
    const held = holdRegistration();
    renderHook(() => useLaunchEvents(vi.fn()));
    await Promise.resolve();
    expect(mocked.launchListen).not.toHaveBeenCalled();

    held.register();

    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());
  });

  it("ignores events emitted after unmount", async () => {
    const onEvent = vi.fn();
    const { unmount } = renderHook(() => useLaunchEvents(onEvent));
    await vi.waitFor(() => expect(mocked.launchListen).toHaveBeenCalled());

    unmount();
    mocked.emit("launch", activate);

    expect(onEvent).not.toHaveBeenCalled();
  });

  it("neither handles events nor calls launchListen when unmounted before the listener is registered", async () => {
    const held = holdRegistration();
    const onEvent = vi.fn();
    const { unmount } = renderHook(() => useLaunchEvents(onEvent));

    unmount();
    held.register();
    await vi.waitFor(() => expect(mocked.on).toHaveBeenCalled());
    await Promise.resolve();
    mocked.emit("launch", activate);

    expect(mocked.launchListen).not.toHaveBeenCalled();
    expect(onEvent).not.toHaveBeenCalled();
  });

  it("logs an error when launchListen rejects", async () => {
    mocked.launchListen.mockRejectedValue({ kind: "internal", message: "Lock poisoned", field: null });

    renderHook(() => useLaunchEvents(vi.fn()));

    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("Listening for launch events failed: Lock poisoned"));
  });
});
