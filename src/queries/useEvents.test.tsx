import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuShortcut } from "../api";
import { DEFAULT_SETTINGS, DEFAULT_STATUS, type createApiMock } from "../test/apiMock";
import { createQueryClient } from "./queryClient";
import { useAppStatus } from "./useAppStatus";
import { useEvents } from "./useEvents";
import { useMenuCommands } from "./useMenuCommands";
import { useMenuShortcuts } from "./useMenuShortcuts";
import { useSettings } from "./useSettings";

const mocked = vi.mocked(api, true);
const emit = (event: "settings_changed" | "launch") => act(async () => (api as ReturnType<typeof createApiMock>).emit(event, null));

const menuItem = (key: string): MenuShortcut => ({ menu: "File", label: "Quit", command: "app:quit", defaultKey: "Mod+Q", key });

function wrapper({ children }: { children: ReactNode }) {
  return <QueryClientProvider client={createQueryClient()}>{children}</QueryClientProvider>;
}

function renderReads() {
  return renderHook(
    () => {
      useEvents();
      return {
        settings: useSettings().data,
        shortcuts: useMenuShortcuts().data,
        commands: useMenuCommands().data,
        status: useAppStatus().data,
      };
    },
    { wrapper },
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
  mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+Q")]);
  mocked.menuCommands.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", key: "Mod+Q" }]);
});

describe("useEvents", () => {
  it("reads the settings again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("system"));
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });

    await emit("settings_changed");

    await waitFor(() => expect(result.current.settings?.appearance).toBe("dark"));
  });

  it("reads the menu's shortcuts again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+Q"));
    mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+J")]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+J"));
  });

  it("reads the palette's menu commands again on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.commands?.[0].key).toBe("Mod+Q"));
    mocked.menuCommands.mockResolvedValue([{ menu: "File", label: "Quit", command: "app:quit", key: "Mod+J" }]);

    await emit("settings_changed");

    await waitFor(() => expect(result.current.commands?.[0].key).toBe("Mod+J"));
  });

  it("leaves the reads alone on an event that makes none stale", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.settings?.appearance).toBe("system"));
    await waitFor(() => expect(result.current.shortcuts?.[0].key).toBe("Mod+Q"));
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance: "dark" });
    mocked.menuShortcuts.mockResolvedValue([menuItem("Mod+J")]);

    await emit("launch");

    expect(result.current.settings?.appearance).toBe("system");
    expect(result.current.shortcuts?.[0].key).toBe("Mod+Q");
  });

  it("leaves the app's status alone on settings_changed", async () => {
    const { result } = renderReads();
    await waitFor(() => expect(result.current.status?.version).toBe("1.2.3"));
    mocked.appStatus.mockResolvedValue({ ...DEFAULT_STATUS, version: "9.9.9" });

    await emit("settings_changed");
    await waitFor(() => expect(result.current.settings).toBeDefined());

    expect(result.current.status?.version).toBe("1.2.3");
  });
});
