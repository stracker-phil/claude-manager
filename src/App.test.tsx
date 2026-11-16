import { act, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./api", async (orig) => ({ ...(await orig<object>()), api: (await import("./test/apiMock")).createApiMock() }));

import { api } from "./api";
import App from "./App";
import { useStore } from "./state/store";
import type { createApiMock } from "./test/apiMock";

const mocked = vi.mocked(api, true) as ReturnType<typeof createApiMock> & ReturnType<typeof vi.mocked<typeof api>>;

beforeEach(() => {
  vi.clearAllMocks();
  mocked.takeLaunchEvents.mockResolvedValue([]);
  useStore.setState({ launchError: null });
});

describe("App", () => {
  it("shows the app name as a heading and no alert when nothing failed", async () => {
    render(<App />);

    expect(await screen.findByRole("heading", { name: "Claude Manager" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows a launch error that waited for the window as an alert", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "No such folder: ~/nowhere" }]);

    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("No such folder: ~/nowhere");
  });

  it("takes the new events and shows their error when a later launch happens", async () => {
    render(<App />);
    await screen.findByRole("heading", { name: "Claude Manager" });
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "Second launch failed" }]);

    await act(async () => mocked.emit("launch", null));

    expect(await screen.findByRole("alert")).toHaveTextContent("Second launch failed");
  });

  it("replaces the shown error with the one of a later launch", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "First failed" }]);
    render(<App />);
    await screen.findByText("First failed");
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "error", message: "Second failed" }]);

    await act(async () => mocked.emit("launch", null));

    expect(await screen.findByRole("alert")).toHaveTextContent("Second failed");
    expect(screen.queryByText("First failed")).not.toBeInTheDocument();
  });

  it("shows no alert for an activate event", async () => {
    mocked.takeLaunchEvents.mockResolvedValue([{ type: "activate" }]);

    render(<App />);

    await screen.findByRole("heading", { name: "Claude Manager" });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("reports a failure to take the launch events and keeps showing the page", async () => {
    mocked.takeLaunchEvents.mockRejectedValue({ kind: "internal", message: "Lock poisoned", field: null });

    render(<App />);

    await screen.findByRole("heading", { name: "Claude Manager" });
    await vi.waitFor(() => expect(mocked.logError).toHaveBeenCalledWith("Taking launch events failed: Lock poisoned"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});
