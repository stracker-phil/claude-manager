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
import { clearCommands, registerCommands } from "./registry";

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
  clearCommands();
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
      registerCommands([{ id: "view.toggleSidebar", title: "Toggle Sidebar", when: () => false, run }]);

      await emit("view.toggleSidebar");

      expect(run).not.toHaveBeenCalled();
      expect(state().sidebarHidden).toBe(false);
    });

    it("runs nothing behind an open sheet, palette or menu", async () => {
      await renderMainCommands();
      for (const role of ["dialog", "alertdialog", "menu"]) {
        const layer = document.createElement("div");
        layer.setAttribute("role", role);
        document.body.append(layer);

        await emit("view.toggleSidebar");

        expect(state().sidebarHidden, role).toBe(false);
        layer.remove();
      }
      await emit("view.toggleSidebar");
      expect(state().sidebarHidden).toBe(true);
    });

    it("still asks Rust's questions over an open sheet", async () => {
      await renderMainCommands();
      const run = vi.fn();
      registerCommands([{ id: "editor.confirmClose", title: "Close Window", run }]);
      const sheet = document.createElement("div");
      sheet.setAttribute("role", "dialog");
      document.body.append(sheet);

      await emit("editor.confirmClose");

      expect(run).toHaveBeenCalled();
      sheet.remove();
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
