import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./api", async (orig) => ({ ...(await orig<object>()), api: (await import("./test/apiMock")).createApiMock() }));

import { api } from "./api";
import App from "./App";
import { createQueryClient } from "./queries/queryClient";
import { resetStore } from "./state/store";
import type { createApiMock } from "./test/apiMock";

const mocked = vi.mocked(api, true) as ReturnType<typeof createApiMock> & ReturnType<typeof vi.mocked<typeof api>>;

const renderApp = () => render(<App client={createQueryClient()} />);

beforeEach(() => {
  vi.clearAllMocks();
  mocked.takeLaunchEvents.mockResolvedValue([]);
  resetStore();
});

describe("App", () => {
  it("shows the shell and no alert when nothing failed", async () => {
    renderApp();

    expect(await screen.findByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows a launch error that waited for the window as an error toast", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "No such folder: ~/nowhere" }]);

    renderApp();

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("No such folder: ~/nowhere");
  });

  it("takes the new events and shows their error when a later launch happens", async () => {
    renderApp();
    await screen.findByRole("region", { name: "Items" });
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "Second launch failed" }]);

    await act(async () => mocked.emit("launch", null));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("Second launch failed");
  });

  it("shows no alert for an activate event", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "activate" }]);

    renderApp();

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.takeLaunchEvents).toHaveBeenCalled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("reports a failure to take the launch events and keeps showing the shell", async () => {
    mocked.takeLaunchEvents.mockRejectedValue({ kind: "internal", message: "Lock poisoned", field: null });

    renderApp();

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("Taking launch events failed: Lock poisoned"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  describe("page commands from the menus", () => {
    it("hides and shows the sidebar on the View menu's Toggle Sidebar", async () => {
      renderApp();
      await screen.findByRole("complementary", { name: "Sidebar" });
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "view.toggleSidebar"));
      expect(screen.queryByRole("complementary", { name: "Sidebar" })).not.toBeInTheDocument();

      await act(async () => mocked.emit("page_command", "view.toggleSidebar"));
      expect(screen.getByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    });

    it("opens the command palette on the menu's Command Palette", async () => {
      renderApp();
      await vi.waitFor(() => expect(mocked.on).toHaveBeenCalledWith("page_command", expect.any(Function)));

      await act(async () => mocked.emit("page_command", "palette.open"));

      expect(await screen.findByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    });
  });
});
