import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { DEFAULT_STATUS } from "../test/apiMock";
import { AboutPage } from "./AboutPage";

const mocked = vi.mocked(api, true);

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <AboutPage />
      <Toasts />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.appStatus.mockResolvedValue(DEFAULT_STATUS);
});

describe("AboutPage", () => {
  it("shows the app's name and version", async () => {
    renderPage();

    expect(await screen.findByRole("heading", { level: 3, name: "Claude Manager" })).toBeInTheDocument();
    expect(screen.getByText("Version 1.2.3")).toBeInTheDocument();
  });

  it("shows a debug build under its own name", async () => {
    mocked.appStatus.mockResolvedValue({ ...DEFAULT_STATUS, name: "Claude Manager (Debug)", debug: true });
    renderPage();

    expect(await screen.findByRole("heading", { level: 3, name: "Claude Manager (Debug)" })).toBeInTheDocument();
  });

  it("shows the buttons before the status arrives", () => {
    mocked.appStatus.mockReturnValue(new Promise(() => {}));
    renderPage();

    expect(screen.getByRole("button", { name: "Show Data Folder" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Log Folder" })).toBeInTheDocument();
    expect(screen.queryByText(/^Version /)).not.toBeInTheDocument();
  });

  it("repeats no About heading, the page title already says it", async () => {
    renderPage();

    await screen.findByText("Version 1.2.3");

    expect(screen.queryByRole("heading", { name: "About" })).not.toBeInTheDocument();
  });

  it.each([
    ["Show Data Folder", "app:data"],
    ["Open Log Folder", "app:logs"],
  ])("runs %s as the command %s", async (name, command) => {
    renderPage();

    await userEvent.click(screen.getByRole("button", { name }));

    expect(mocked.runCommand).toHaveBeenCalledWith(command);
  });

  it.each([
    ["Show Data Folder", "Could not show the data folder: No such folder"],
    ["Open Log Folder", "Could not open the log folder: No such folder"],
  ])("shows an error toast when %s fails", async (name, message) => {
    mocked.runCommand.mockRejectedValue({ kind: "not_found", message: "No such folder", code: null });
    renderPage();

    await userEvent.click(screen.getByRole("button", { name }));

    expect(await screen.findByText(message)).toBeInTheDocument();
  });
});
