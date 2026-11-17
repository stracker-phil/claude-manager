import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ComponentProps } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { resetList } from "../list/state";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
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
  resetStore();
  resetList({ restored: true });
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

  it("gives the list pane its search, toggles and item list", () => {
    renderShell();

    const items = screen.getByRole("region", { name: "Items" });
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
});
