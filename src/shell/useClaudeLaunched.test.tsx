import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type EventName, type EventPayloads } from "../api";
import { resetStore, useStore } from "../state/store";
import type { createApiMock } from "../test/apiMock";
import { useClaudeLaunched } from "./useClaudeLaunched";

const emit = <E extends EventName>(event: E, payload: EventPayloads[E]) =>
  act(async () => (api as ReturnType<typeof createApiMock>).emit(event, payload));

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("useClaudeLaunched", () => {
  it("shows a success toast with the message when Claude Code was launched", async () => {
    renderHook(() => useClaudeLaunched());

    await emit("claude_launched", { ok: true, message: "Opened Claude Code in northwind-notes" });

    expect(useStore.getState().toasts).toMatchObject([{ kind: "success", message: "Opened Claude Code in northwind-notes" }]);
  });

  it("shows an error toast with the message when the launch failed", async () => {
    renderHook(() => useClaudeLaunched());

    await emit("claude_launched", { ok: false, message: "Ghostty isn't installed" });

    expect(useStore.getState().toasts).toMatchObject([{ kind: "error", message: "Ghostty isn't installed" }]);
  });

  it("stops listening once unmounted", async () => {
    const { unmount } = renderHook(() => useClaudeLaunched());
    await emit("claude_launched", { ok: true, message: "First" });
    unmount();
    await act(async () => undefined);

    await emit("claude_launched", { ok: true, message: "Second" });

    expect(useStore.getState().toasts.map((t) => t.message)).toEqual(["First"]);
  });
});
