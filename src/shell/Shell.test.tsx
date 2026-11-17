import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { resetStore, useStore } from "../state/store";
import { Shell } from "./Shell";

const sidebar = () => screen.queryByRole("complementary", { name: "Sidebar" });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("Shell", () => {
  it("shows the sidebar, toolbar, items, detail and status landmarks", () => {
    render(<Shell />);

    expect(sidebar()).toBeInTheDocument();
    expect(screen.getByRole("banner", { name: "Toolbar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo", { name: "Status" })).toBeInTheDocument();
  });

  it("says in both panes that there is nothing to show yet", () => {
    render(<Shell />);

    expect(screen.getByRole("region", { name: "Items" })).toHaveTextContent("No environment open yet.");
    expect(screen.getByRole("region", { name: "Detail" })).toHaveTextContent("Select an item to see what it loads and what it costs.");
  });

  it("shows its status content in the status bar", () => {
    render(<Shell status={<span>≈ 1.2k tokens</span>} />);

    expect(screen.getByRole("contentinfo", { name: "Status" })).toHaveTextContent("≈ 1.2k tokens");
  });

  it("removes only the sidebar when it is hidden", () => {
    resetStore({ sidebarHidden: true });

    render(<Shell />);

    expect(sidebar()).not.toBeInTheDocument();
    expect(screen.getByRole("banner", { name: "Toolbar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.getByRole("contentinfo", { name: "Status" })).toBeInTheDocument();
  });

  it("takes the sidebar away and brings it back as it is toggled", () => {
    render(<Shell />);

    act(() => useStore.getState().toggleSidebar());
    expect(sidebar()).not.toBeInTheDocument();

    act(() => useStore.getState().toggleSidebar());
    expect(sidebar()).toBeInTheDocument();
  });
});
