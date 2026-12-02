import { registerPageCommands, useOverlay, type OverlayKind } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { DEFAULT_SETTINGS, type createApiMock } from "../test/apiMock";
import { useMainCommands } from "./index";

const mocked = vi.mocked(api, true);
const emit = (id: string) => act(async () => (api as ReturnType<typeof createApiMock>).emit("page_command", id));
const state = () => useStore.getState();

function wrapper({ children }: { children: ReactNode }) {
  return <QueryClientProvider client={createQueryClient()}>{children}</QueryClientProvider>;
}

async function renderMainCommands() {
  const view = renderHook(() => useMainCommands(), { wrapper });
  await waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));
  return view;
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
});

describe("useMainCommands", () => {
  describe("page_command", () => {
    it("runs the registered command the event names", async () => {
      await renderMainCommands();

      await emit("view.toggleSidebar");
      expect(state().sidebarHidden).toBe(true);

      await emit("palette.open");
      expect(state().paletteOpen).toBe(true);
    });

    it("ignores an id no command has", async () => {
      await renderMainCommands();

      await emit("view.nothing");

      expect(state().sidebarHidden).toBe(false);
      expect(state().paletteOpen).toBe(false);
    });

    it("runs nothing while the command is disabled", async () => {
      await renderMainCommands();
      const run = vi.fn();
      registerPageCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", when: () => false, run }]);

      await emit("view.toggleSidebar");

      expect(run).not.toHaveBeenCalled();
      expect(state().sidebarHidden).toBe(false);
    });

    it.each<OverlayKind>(["sheet", "popover"])("runs nothing behind an open %s, and runs again once it closes", async (kind) => {
      await renderMainCommands();
      const overlay = renderHook(() => useOverlay(kind));

      await emit("view.toggleSidebar");
      expect(state().sidebarHidden).toBe(false);

      overlay.unmount();
      await emit("view.toggleSidebar");
      expect(state().sidebarHidden).toBe(true);
    });

    it("runs a command over a float such as a toast", async () => {
      await renderMainCommands();
      renderHook(() => useOverlay("float"));

      await emit("view.toggleSidebar");

      expect(state().sidebarHidden).toBe(true);
    });

    it("still asks Rust's questions over an open sheet", async () => {
      await renderMainCommands();
      const run = vi.fn();
      registerPageCommands([{ id: "editor.confirmClose", title: "Close Window", aboveOverlays: true, run }]);
      renderHook(() => useOverlay("sheet"));

      await emit("editor.confirmClose");

      expect(run).toHaveBeenCalled();
    });

    it("stops listening once the window's commands unmount", async () => {
      const { unmount } = await renderMainCommands();

      unmount();
      await emit("view.toggleSidebar");

      expect(state().sidebarHidden).toBe(false);
    });
  });

  describe("the owner's keys", () => {
    it("runs a command from the key the owner gave it", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, shortcuts: { "palette.open": "Mod+K" } });
      await renderMainCommands();

      await waitFor(async () => {
        await userEvent.keyboard("{Meta>}k{/Meta}");
        expect(state().paletteOpen).toBe(true);
      });
    });

    it("leaves a command without a key alone when no key was given", async () => {
      await renderMainCommands();

      await userEvent.keyboard("{Meta>}k{/Meta}");

      expect(state().paletteOpen).toBe(false);
    });
  });
});
