import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { ConfirmHost, Toasts } from "@burrow/ui";
import { createQueryClient } from "../../queries/queryClient";
import { resetStore } from "../../state/store";
import { DEFAULT_SETTINGS } from "../../test/apiMock";
import { historyInfo } from "../../test/history";
import { PrivacyPage } from "./PrivacyPage";

const mocked = vi.mocked(api, true);

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <PrivacyPage />
      <Toasts />
      <ConfirmHost />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.runCommand.mockReset().mockResolvedValue(undefined);
  mocked.historyInfo.mockReset().mockResolvedValue(historyInfo());
  mocked.clearHistory.mockReset().mockResolvedValue(undefined);
  mocked.logError.mockReset().mockResolvedValue(undefined);
  mocked.getSettings.mockReset().mockResolvedValue(DEFAULT_SETTINGS);
  mocked.setRecordUsage.mockReset().mockResolvedValue(undefined);
  resetStore();
});

describe("PrivacyPage", () => {
  it("lists what Claude Manager keeps on this Mac and where", () => {
    renderPage();

    const storage = screen.getByRole("region", { name: "On this Mac" });
    expect(storage).toHaveTextContent("Your appearance, shortcuts, terminal and Claude Code’s core share");
    expect(storage).toHaveTextContent("Read where Claude Code keeps them");
  });

  it("says Claude Manager has no network code", () => {
    renderPage();

    const network = screen.getByRole("region", { name: "Network" });
    expect(network).toHaveTextContent("No network code");
    expect(network).toHaveTextContent("links open in your browser");
  });

  describe("History", () => {
    const clearButton = () => screen.findByRole("button", { name: "Clear History…" });

    it("says what the history keeps and how many changes it holds", async () => {
      renderPage();

      expect(await screen.findByText(/12 changes kept · the last 200, for 30 days\./)).toBeInTheDocument();
    });

    it("leaves out the count until Rust has answered", () => {
      mocked.historyInfo.mockReturnValue(new Promise(() => {}));
      renderPage();

      expect(screen.getByText(/What each change you apply replaced/)).not.toHaveTextContent("kept");
    });

    it("turns Clear History… off while the history is empty", async () => {
      mocked.historyInfo.mockResolvedValue(historyInfo({ entries: 0, text: "No changes kept · the last 200, for 30 days" }));
      renderPage();
      await screen.findByText(/No changes kept/);

      expect(await clearButton()).toBeDisabled();
    });

    it("asks before clearing and names what stays", async () => {
      renderPage();
      await screen.findByText(/12 changes kept/);
      await userEvent.click(await clearButton());

      const sheet = await screen.findByRole("alertdialog", { name: "Clear the history?" });

      expect(sheet).toHaveTextContent("The changes made so far can no longer be reverted.");
      expect(mocked.clearHistory).not.toHaveBeenCalled();
    });

    it("clears the history and says so when the owner confirms", async () => {
      renderPage();
      await screen.findByText(/12 changes kept/);
      await userEvent.click(await clearButton());

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Clear History" }));

      expect(await screen.findByText("Cleared the history")).toBeInTheDocument();
      expect(mocked.clearHistory).toHaveBeenCalled();
    });

    it("clears nothing when the owner cancels the question", async () => {
      renderPage();
      await screen.findByText(/12 changes kept/);
      await userEvent.click(await clearButton());

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Cancel" }));

      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
      expect(mocked.clearHistory).not.toHaveBeenCalled();
      expect(screen.queryByText("Cleared the history")).not.toBeInTheDocument();
    });

    it("shows the failure inside the sheet, keeps it open and announces no success when clearing fails", async () => {
      mocked.clearHistory.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();
      await screen.findByText(/12 changes kept/);
      await userEvent.click(await clearButton());

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Clear History" }));

      const sheet = screen.getByRole("alertdialog", { name: "Clear the history?" });
      expect(await within(sheet).findByRole("alert")).toHaveTextContent("Disk full");
      expect(screen.queryByText("Cleared the history")).not.toBeInTheDocument();
    });

    it("closes the sheet once the clearing succeeds", async () => {
      renderPage();
      await screen.findByText(/12 changes kept/);
      await userEvent.click(await clearButton());

      await userEvent.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Clear History" }));

      await screen.findByText("Cleared the history");
      expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    });
  });

  describe("Usage", () => {
    const usage = () => screen.findByRole("region", { name: "Usage" });
    /** The switch once the settings have loaded and it is enabled. */
    const loadedSwitch = async () => {
      const toggle = await within(await usage()).findByRole("switch", { name: /Record usage/ });
      await vi.waitFor(() => expect(toggle).toBeEnabled());
      return toggle;
    };

    it("shows the Record usage switch on while the setting is on", async () => {
      renderPage();

      expect(await loadedSwitch()).toBeChecked();
    });

    it("shows the Record usage switch off while the setting is off", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, recordUsage: false });
      renderPage();

      expect(await loadedSwitch()).not.toBeChecked();
    });

    it("tells Rust to stop recording when the owner turns the switch off", async () => {
      renderPage();

      await userEvent.click(await loadedSwitch());

      expect(mocked.setRecordUsage).toHaveBeenCalledWith(false);
    });

    it("runs app:usageLog when Show Usage Log is clicked", async () => {
      renderPage();

      await userEvent.click(await within(await usage()).findByRole("button", { name: "Show Usage Log" }));

      expect(mocked.runCommand).toHaveBeenCalledWith("app:usageLog");
    });

    it("shows an error toast when saving the setting fails", async () => {
      mocked.setRecordUsage.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();

      await userEvent.click(await loadedSwitch());

      expect(await screen.findByText("Could not save the setting: Disk full")).toBeInTheDocument();
    });
  });

  it("lists the data folder row among what is kept on this Mac", () => {
    renderPage();

    const storage = within(screen.getByRole("region", { name: "On this Mac" }));
    expect(storage.getByText("Data folder")).toBeInTheDocument();
    expect(storage.getByRole("button", { name: "Show Data Folder" })).toBeInTheDocument();
  });

  it("runs app:data when Show Data Folder is clicked", async () => {
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Show Data Folder" }));

    expect(mocked.runCommand).toHaveBeenCalledWith("app:data");
  });

  it("shows an error toast when Show Data Folder fails", async () => {
    mocked.runCommand.mockRejectedValue({ kind: "not_found", message: "No such folder", code: null });
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Show Data Folder" }));

    expect(await screen.findByText("Could not show the data folder: No such folder")).toBeInTheDocument();
  });
});
