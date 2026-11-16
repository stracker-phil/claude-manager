import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./api", async (orig) => ({ ...(await orig<object>()), api: (await import("./test/apiMock")).createApiMock() }));

import { api } from "./api";
import App from "./App";
import { resetStore } from "./state/store";
import type { createApiMock } from "./test/apiMock";

const mocked = vi.mocked(api, true) as ReturnType<typeof createApiMock> & ReturnType<typeof vi.mocked<typeof api>>;

beforeEach(() => {
  vi.clearAllMocks();
  mocked.takeLaunchEvents.mockResolvedValue([]);
  resetStore();
});

describe("App", () => {
  it("shows the shell and no alert when nothing failed", async () => {
    render(<App />);

    expect(await screen.findByRole("complementary", { name: "Sidebar" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Items" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Detail" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows a launch error that waited for the window as an error toast", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "No such folder: ~/nowhere" }]);

    render(<App />);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("No such folder: ~/nowhere");
  });

  it("takes the new events and shows their error when a later launch happens", async () => {
    render(<App />);
    await screen.findByRole("region", { name: "Items" });
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "Second launch failed" }]);

    await act(async () => mocked.emit("launch", null));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Something went wrong");
    expect(alert).toHaveTextContent("Second launch failed");
  });

  it("shows no alert for an activate event", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "activate" }]);

    render(<App />);

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.takeLaunchEvents).toHaveBeenCalled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("reports a failure to take the launch events and keeps showing the shell", async () => {
    mocked.takeLaunchEvents.mockRejectedValue({ kind: "internal", message: "Lock poisoned", field: null });

    render(<App />);

    await screen.findByRole("region", { name: "Items" });
    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("Taking launch events failed: Lock poisoned"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
