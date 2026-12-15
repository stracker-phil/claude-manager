import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type AppStatus } from "../api";
import { Toasts } from "@burrow/ui";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { DEFAULT_STATUS } from "../test/apiMock";
import { StatusPage } from "./StatusPage";

const mocked = vi.mocked(api, true);
const writeText = vi.mocked(navigator.clipboard.writeText);

const status = (patch: Partial<AppStatus> = {}): AppStatus => ({ ...DEFAULT_STATUS, ...patch });

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <StatusPage />
      <Toasts />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  writeText.mockResolvedValue(undefined);
  mocked.appStatus.mockResolvedValue(status());
});

describe("StatusPage", () => {
  it("shows the name, version, release build, folders and socket", async () => {
    renderPage();

    expect(await screen.findByRole("region", { name: "Claude Manager" })).toBeInTheDocument();
    expect(screen.getByText("1.2.3")).toBeInTheDocument();
    expect(screen.getByText("Release")).toBeInTheDocument();
    expect(screen.getByText("~/Library/Application Support/com.example.claude-manager")).toBeInTheDocument();
    expect(screen.getByText("~/Library/Logs/com.example.claude-manager")).toBeInTheDocument();
    expect(screen.getByText("~/Library/Application Support/com.example.claude-manager/cli.sock")).toBeInTheDocument();
  });

  it.each(["Claude Manager's settings.", "The command line asks the running app through it.", "Lets the shell and Launcher open projects here."])(
    "explains the row with the description %j",
    async (description) => {
      renderPage();

      expect(await screen.findByText(description)).toBeInTheDocument();
    },
  );

  it("names a debug build in the heading and shows it as Debug", async () => {
    mocked.appStatus.mockResolvedValue(status({ name: "Claude Manager (Debug)", debug: true }));
    renderPage();

    expect(await screen.findByRole("region", { name: "Claude Manager (Debug)" })).toBeInTheDocument();
    expect(screen.getByText("Debug")).toBeInTheDocument();
  });

  it.each([
    [{ path: "~/.local/bin/claude-manager", link: "installed" as const }, "Installed at ~/.local/bin/claude-manager"],
    [{ path: "~/.local/bin/claude-manager", link: "notInstalled" as const }, "Not installed (~/.local/bin/claude-manager)"],
    [{ path: "~/.local/bin/claude-manager", link: "notApplicable" as const }, "Not linked for debug builds"],
  ])("describes the command line link %j", async (commandLine, text) => {
    mocked.appStatus.mockResolvedValue(status({ commandLine }));
    renderPage();

    expect(await screen.findByText(text)).toBeInTheDocument();
  });

  describe("files reset at launch", () => {
    it("shows a Settings row marked Reset at launch that names the kept file", async () => {
      mocked.appStatus.mockResolvedValue(
        status({ resetAtLaunch: [{ file: "settings.json", label: "Settings", keptAs: "settings.json.20260301-090000.corrupt" }] }),
      );
      renderPage();

      expect(await screen.findByText("Settings")).toBeInTheDocument();
      expect(screen.getByText("Reset at launch")).toBeInTheDocument();
      expect(screen.getByText(/The old file is kept in the data folder as settings\.json\.20260301-090000\.corrupt\./)).toBeInTheDocument();
    });

    it("shows no Reset at launch text when no file was reset", async () => {
      renderPage();

      await screen.findByRole("region", { name: "Claude Manager" });
      expect(screen.queryByText("Reset at launch")).not.toBeInTheDocument();
    });
  });

  it("shows nothing while the status is loading", () => {
    mocked.appStatus.mockReturnValue(new Promise(() => {}));
    renderPage();

    expect(screen.queryByRole("region")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows an alert when the status cannot be read", async () => {
    mocked.appStatus.mockRejectedValue({ kind: "io", message: "Permission denied", code: null });
    renderPage();

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not read the status: Permission denied");
  });

  describe("copying a value", () => {
    it("copies the value on a click and says so in a toast", async () => {
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "1.2.3" }));

      expect(writeText).toHaveBeenCalledWith("1.2.3");
      expect(await screen.findByRole("status")).toHaveTextContent("Copied Version");
    });

    it("copies the data folder's path", async () => {
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "~/Library/Application Support/com.example.claude-manager" }));

      expect(writeText).toHaveBeenCalledWith("~/Library/Application Support/com.example.claude-manager");
      expect(await screen.findByRole("status")).toHaveTextContent("Copied Data folder");
    });

    it("copies the command line's description as shown", async () => {
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "Installed at ~/.local/bin/claude-manager" }));

      expect(writeText).toHaveBeenCalledWith("Installed at ~/.local/bin/claude-manager");
    });

    it("offers each value as a click to copy", async () => {
      renderPage();

      expect(await screen.findByRole("button", { name: "1.2.3" })).toHaveAttribute("title", "Click to copy");
    });

    it("shows an error toast when the clipboard refuses", async () => {
      writeText.mockRejectedValue(new Error("Denied"));
      renderPage();

      await userEvent.click(await screen.findByRole("button", { name: "1.2.3" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Could not copy");
    });
  });
});
