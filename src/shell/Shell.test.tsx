import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { PANE_LAYOUT } from "../test/apiMock";
import { useSessions } from "../sessions/state";
import { listView } from "../test/listView";
import { Shell } from "./Shell";

const mocked = vi.mocked(api, true);
const sidebar = () => screen.queryByRole("complementary", { name: "Sidebar" });

const renderShell = (props: ComponentProps<typeof Shell> = {}) =>
  render(
    <QueryClientProvider client={createQueryClient()}>
      <Shell {...props} />
    </QueryClientProvider>,
  );

beforeEach(() => {
  vi.clearAllMocks();
  mocked.listView.mockResolvedValue(listView());
  mocked.paneLayout.mockResolvedValue(PANE_LAYOUT);
  resetStore();
  resetList({ restored: true });
  useSessions.setState({ session: null });
});

describe("Shell", () => {
  it("shows the sidebar, toolbar, items, detail and status landmarks", () => {
    renderShell();

    expect(sidebar()).toBeInTheDocument();
    expect(screen.getByRole("banner", { name: "Toolbar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo", { name: "Status" })).toBeInTheDocument();
  });

  it("gives the list pane its search, toggles and item list", async () => {
    renderShell();

    const items = screen.getByRole("region", { name: "Items" });
    expect(items).toContainElement(screen.getByRole("button", { name: "Search" }));
    expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(items).toContainElement(screen.getByRole("searchbox", { name: "Search" }));
    expect(items).toContainElement(screen.getByRole("button", { name: "Every Session Only" }));
    expect(items).toContainElement(screen.getByRole("button", { name: "Sort by Cost" }));
    expect(items).toContainElement(screen.getByRole("listbox", { name: "Items" }));
  });

  it("shows the sidebar's groups and the list's rows once Rust has answered", async () => {
    renderShell();

    expect(await screen.findByRole("option", { name: "CLAUDE.md" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^User/ })).toHaveTextContent("4");
  });

  it("shows the environment overview in the detail pane while the Environment row is selected", async () => {
    resetList({ restored: true, sidebar: { kind: "environment" } });
    renderShell();

    expect(await screen.findByRole("article", { name: "Environment" })).toBeInTheDocument();
  });

  it("shows the cost summary in the sidebar once Rust has answered", async () => {
    renderShell();

    expect(await screen.findByRole("group", { name: "Context usage" })).toBeInTheDocument();
  });

  describe("on the Sessions page", () => {
    beforeEach(() => {
      useSessions.setState({ session: null });
      resetList({ restored: true, sidebar: { kind: "sessionPreview" }, mode: "files" });
    });

    it("swaps the item list for the sessions in the list pane, without the item controls or the load legend", async () => {
      renderShell();

      const pane = screen.getByRole("region", { name: "Sessions" });
      expect(within(pane).getByText("Sessions")).toBeInTheDocument();
      expect(await within(pane).findByText("2 past sessions")).toBeInTheDocument();
      expect(within(pane).getByRole("listbox", { name: "Sessions" })).toBeInTheDocument();
      expect(screen.queryByRole("region", { name: "Items" })).not.toBeInTheDocument();
      expect(within(pane).queryByRole("button", { name: "Sort by Cost" })).not.toBeInTheDocument();
      expect(within(pane).queryByRole("listbox", { name: "Items" })).not.toBeInTheDocument();
      expect(screen.queryByLabelText("Legend")).not.toBeInTheDocument();
    });

    it("shows the preview in the detail pane, then the clicked session", async () => {
      renderShell();
      expect(await screen.findByRole("article", { name: "Session Preview" })).toBeInTheDocument();

      await userEvent.click(await screen.findByRole("option", { name: "Tidy the release notes" }));

      expect(await screen.findByRole("article", { name: "Session" })).toBeInTheDocument();
      expect(screen.queryByRole("article", { name: "Session Preview" })).not.toBeInTheDocument();
    });
  });

  it("asks the owner to select an item in the detail pane when a group is selected", () => {
    resetList({ restored: true, sidebar: { kind: "group", key: "user" } });
    renderShell();

    expect(screen.getByRole("region", { name: "Detail" })).toHaveTextContent("Select an item to see what it loads and what it costs.");
  });

  it("shows the selected item in the detail pane", async () => {
    renderShell();

    await userEvent.click(await screen.findByRole("option", { name: "Release Notes" }));

    expect(await screen.findByRole("heading", { name: "Release Notes" })).toBeInTheDocument();
    expect(mocked.itemDetail).toHaveBeenCalledWith("skill:release-notes");
  });

  it("gives the detail pane its Outline, Show Source and Reveal in Finder buttons once an item is selected", async () => {
    renderShell();
    const detail = screen.getByRole("region", { name: "Detail" });
    expect(within(detail).queryByRole("button", { name: "Outline" })).not.toBeInTheDocument();

    await userEvent.click(await screen.findByRole("option", { name: "Release Notes" }));

    expect(within(detail).getByRole("button", { name: "Outline" })).toBeDisabled();
    expect(within(detail).getByRole("button", { name: "Show Source" })).toBeDisabled();
    expect(within(detail).getByRole("button", { name: "Reveal in Finder" })).toBeEnabled();
  });

  it("asks Rust for the list matching what is typed in the search", async () => {
    renderShell();
    await screen.findByRole("option", { name: "CLAUDE.md" });

    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    await userEvent.type(screen.getByRole("searchbox", { name: "Search" }), "style");

    await vi.waitFor(() => expect(mocked.listView).toHaveBeenLastCalledWith({ mode: "sources", group: null, search: "style", everySessionOnly: false, sortByCost: false }));
  });

  it("asks Rust for the selected group in the selected mode", async () => {
    renderShell();
    await screen.findByRole("option", { name: "CLAUDE.md" });

    await userEvent.click(screen.getByRole("button", { name: "Types" }));
    await userEvent.click(screen.getByRole("button", { name: /^User/ }));

    await vi.waitFor(() => expect(mocked.listView).toHaveBeenLastCalledWith({ mode: "types", group: "user", search: "", everySessionOnly: false, sortByCost: false }));
  });

  it("asks Rust for nothing until the saved state has been restored", async () => {
    resetList({ restored: false });

    renderShell();

    await act(async () => {});
    expect(mocked.listView).not.toHaveBeenCalled();
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
  });

  it("shows its status content in the status bar", () => {
    renderShell({ status: <span>≈ 1.2k tokens</span> });

    expect(screen.getByRole("contentinfo", { name: "Status" })).toHaveTextContent("≈ 1.2k tokens");
  });

  it("removes only the sidebar when it is hidden", () => {
    resetStore({ sidebarHidden: true });

    renderShell();

    expect(sidebar()).not.toBeInTheDocument();
    expect(screen.getByRole("banner", { name: "Toolbar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo", { name: "Status" })).toBeInTheDocument();
  });

  it("takes the sidebar away and brings it back as it is toggled", () => {
    renderShell();

    act(() => useStore.getState().toggleSidebar());
    expect(sidebar()).not.toBeInTheDocument();

    act(() => useStore.getState().toggleSidebar());
    expect(sidebar()).toBeInTheDocument();
  });

  it("shows the selection's title and subtitle above the list", async () => {
    renderShell();

    const items = screen.getByRole("region", { name: "Items" });
    expect(await within(items).findByText("3 of 5 load every session · 1.1k tokens")).toBeInTheDocument();
    expect(within(items).getByText("All Items")).toBeInTheDocument();
  });

  describe("load legend", () => {
    it("shows what the dots mean in Files mode", () => {
      resetList({ restored: true, mode: "files" });

      renderShell();

      expect(screen.getByLabelText("Legend")).toBeInTheDocument();
    });

    it.each(["sources", "types"] as const)("is left out in %s mode", (mode) => {
      resetList({ restored: true, mode });

      renderShell();

      expect(screen.queryByLabelText("Legend")).not.toBeInTheDocument();
    });
  });

  describe("pane widths", () => {
    const shell = () => sidebar()!.parentElement!;
    const clientWidth = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth");

    beforeEach(() => {
      Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 1400 });
      HTMLElement.prototype.setPointerCapture = () => {};
    });

    afterEach(() => {
      if (clientWidth) Object.defineProperty(HTMLElement.prototype, "clientWidth", clientWidth);
      else Reflect.deleteProperty(HTMLElement.prototype, "clientWidth");
    });

    it("sizes the sidebar and the list from the saved widths", async () => {
      mocked.paneLayout.mockResolvedValue({ ...PANE_LAYOUT, widths: { sidebar: 230, list: 500 } });

      renderShell();

      await screen.findByRole("separator", { name: "List Width" });
      expect(shell().style.getPropertyValue("--sidebar-width")).toBe("230px");
      expect(shell().style.getPropertyValue("--list-width")).toBe("500px");
    });

    it("widens the list by dragging its edge and saves both widths", async () => {
      renderShell();
      const handle = await screen.findByRole("separator", { name: "List Width" });

      await userEvent.pointer([
        { keys: "[MouseLeft>]", target: handle, coords: { clientX: 700 } },
        { coords: { clientX: 760 } },
        { keys: "[/MouseLeft]" },
      ]);

      expect(mocked.setPaneWidths).toHaveBeenCalledWith({ sidebar: 248, list: 480 });
      await vi.waitFor(() => expect(screen.getByRole("separator", { name: "List Width" })).toHaveAttribute("aria-valuenow", "480"));
    });

    it("puts the default sidebar width back on a double-click of its edge", async () => {
      mocked.paneLayout.mockResolvedValue({ ...PANE_LAYOUT, widths: { sidebar: 330, list: 420 } });
      renderShell();

      await userEvent.dblClick(await screen.findByRole("separator", { name: "Sidebar Width" }));

      expect(mocked.setPaneWidths).toHaveBeenCalledWith({ sidebar: 248, list: 420 });
    });

    it("has no sidebar edge while the sidebar is hidden", async () => {
      resetStore({ sidebarHidden: true });

      renderShell();

      expect(await screen.findByRole("separator", { name: "List Width" })).toBeInTheDocument();
      expect(screen.queryByRole("separator", { name: "Sidebar Width" })).not.toBeInTheDocument();
    });
  });
});
