import { useBindingLabel, withKey } from "@burrow/ui";
import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type MenuShortcut } from "../api";
import { MENU_SHORTCUTS_KEY } from "../queries/useMenuShortcuts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { useMenuKeys } from "./useMenuKeys";

const mocked = vi.mocked(api, true);

const shortcut = (command: string, key: string | null): MenuShortcut => ({ menu: "File", label: command, command, defaultKey: key, key });

function Harness() {
  useMenuKeys();
  const label = useBindingLabel("project:open");
  return (
    <>
      <button type="button" data-command="project:open" title="Open Project">
        Open
      </button>
      <button type="button" data-command="claude:launch" title="Launch Claude Code">
        Launch
      </button>
      <output aria-label="Open Project key">{label}</output>
    </>
  );
}

const tooltip = (name: string) => {
  const button = screen.getByRole("button", { name });
  return withKey(button.getAttribute("title") ?? "", button.getAttribute("data-command") ?? "");
};

const client = createQueryClient();

function renderHarness() {
  render(
    <QueryClientProvider client={client}>
      <Harness />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  client.clear();
});

describe("useMenuKeys", () => {
  it("names the native menu's key in the tooltip of a control with a data-command and in its binding label", async () => {
    mocked.menuShortcuts.mockResolvedValue([shortcut("project:open", "Mod+O"), shortcut("claude:launch", "Mod+Shift+L")]);

    renderHarness();

    await waitFor(() => expect(screen.getByLabelText("Open Project key")).toHaveTextContent("⌘O"));
    expect(tooltip("Open")).toBe("Open Project (⌘O)");
    expect(tooltip("Launch")).toBe("Launch Claude Code (⇧⌘L)");
  });

  it("shows only the name until the keys have been read", () => {
    mocked.menuShortcuts.mockReturnValue(new Promise(() => {}));

    renderHarness();

    expect(tooltip("Open")).toBe("Open Project");
    expect(screen.getByLabelText("Open Project key")).toBeEmptyDOMElement();
  });

  it("replaces the earlier keys when the list changes", async () => {
    mocked.menuShortcuts.mockResolvedValue([shortcut("project:open", "Mod+O"), shortcut("claude:launch", "Mod+Shift+L")]);
    renderHarness();
    await waitFor(() => expect(tooltip("Open")).toBe("Open Project (⌘O)"));

    mocked.menuShortcuts.mockResolvedValue([shortcut("project:open", "Mod+P")]);
    await client.invalidateQueries({ queryKey: MENU_SHORTCUTS_KEY });

    await waitFor(() => expect(tooltip("Open")).toBe("Open Project (⌘P)"));
    expect(tooltip("Launch")).toBe("Launch Claude Code");
  });

  it("sets no keys when reading them fails", async () => {
    mocked.menuShortcuts.mockRejectedValue({ kind: "io", message: "Permission denied", code: null });

    renderHarness();

    await waitFor(() => expect(mocked.menuShortcuts).toHaveBeenCalled());
    await waitFor(() => expect(client.getQueryState(MENU_SHORTCUTS_KEY)?.status).toBe("error"));
    expect(tooltip("Open")).toBe("Open Project");
    expect(screen.getByLabelText("Open Project key")).toBeEmptyDOMElement();
  });
});
