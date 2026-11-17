import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { DEFAULT_SETTINGS, DEFAULT_TERMINALS } from "../test/apiMock";
import { ClaudeCodePage } from "./ClaudeCodePage";

const mocked = vi.mocked(api, true);

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <ClaudeCodePage />
      <Toasts />
    </QueryClientProvider>,
  );
}

const picker = async () => within(await screen.findByRole("group", { name: "Terminal" }));
const coreField = async () => screen.findByRole("textbox", { name: "Claude Code core" });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
  mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS);
  mocked.setTerminal.mockResolvedValue(undefined);
  mocked.setCoreTokens.mockResolvedValue(undefined);
});

describe("ClaudeCodePage", () => {
  describe("the terminal", () => {
    it("offers one segment per terminal app", async () => {
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("button", { name: "Terminal" })).toBeInTheDocument();
      expect(segments.getAllByRole("button").map((b) => b.textContent)).toEqual(["Terminal", "iTerm", "Ghostty", "Warp"]);
    });

    it("presses only the chosen terminal", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, terminal: "iterm" });
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("button", { name: "iTerm", pressed: true })).toBeInTheDocument();
      expect(segments.getAllByRole("button", { pressed: true })).toHaveLength(1);
    });

    it("turns off the terminals that are not installed and says so in their tooltip", async () => {
      renderPage();

      const segments = await picker();
      await segments.findByRole("button", { name: "Terminal" });

      expect(segments.getByRole("button", { name: "Terminal" })).toBeEnabled();
      for (const name of ["iTerm", "Ghostty", "Warp"]) {
        expect(segments.getByRole("button", { name })).toBeDisabled();
        expect(segments.getByRole("button", { name })).toHaveAttribute("title", `${name} isn't installed`);
      }
    });

    it("keeps the chosen terminal on even when it is no longer installed", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, terminal: "warp" });
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("button", { name: "Warp", pressed: true })).toBeEnabled();
    });

    it("saves the terminal that is clicked", async () => {
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();
      const segments = await picker();

      await userEvent.click(await segments.findByRole("button", { name: "Ghostty" }));

      expect(mocked.setTerminal).toHaveBeenCalledWith("ghostty");
    });

    it("shows an error toast when saving fails", async () => {
      mocked.setTerminal.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();
      const segments = await picker();

      await userEvent.click(await segments.findByRole("button", { name: "iTerm" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the terminal: Disk full");
    });
  });

  describe("the Claude Code core share", () => {
    it("shows the setting in tokens", async () => {
      renderPage();

      expect(await screen.findByDisplayValue("16000")).toBe(await coreField());
      expect(screen.getByText("tokens")).toBeInTheDocument();
    });

    it("saves a new number on Enter", async () => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "20000{Enter}");

      expect(mocked.setCoreTokens).toHaveBeenCalledWith(20000);
    });

    it("saves a new number when the field loses the focus", async () => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), " 12000 ");
      await userEvent.tab();

      expect(mocked.setCoreTokens).toHaveBeenCalledWith(12000);
    });

    it.each(["many", "12.5", "-3", ""])("asks for a whole number instead of saving %j", async (text) => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      if (text) await userEvent.type(await coreField(), text);
      await userEvent.keyboard("{Enter}");

      expect(await screen.findByText("Enter a whole number of tokens")).toBeInTheDocument();
      expect(await coreField()).toBeInvalid();
      expect(mocked.setCoreTokens).not.toHaveBeenCalled();
    });

    it("makes no call when the number is unchanged", async () => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.click(await coreField());
      await userEvent.keyboard("{Enter}");

      expect(mocked.setCoreTokens).not.toHaveBeenCalled();
      expect(screen.queryByText("Enter a whole number of tokens")).not.toBeInTheDocument();
    });

    it("shows the limit Rust names for the field", async () => {
      mocked.setCoreTokens.mockRejectedValue({ kind: "invalid", message: "Invalid", field: { path: "coreTokens", message: "At most 200000 tokens" } });
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "999999{Enter}");

      expect(await screen.findByText("At most 200000 tokens")).toBeInTheDocument();
      expect(await coreField()).toBeInvalid();
    });

    it("shows the error's message when it names no field", async () => {
      mocked.setCoreTokens.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "20000{Enter}");

      expect(await screen.findByText("Disk full")).toBeInTheDocument();
    });

    it("clears the error once a number is saved", async () => {
      renderPage();
      await screen.findByDisplayValue("16000");
      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "many{Enter}");
      await screen.findByText("Enter a whole number of tokens");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "18000{Enter}");

      await vi.waitFor(() => expect(screen.queryByText("Enter a whole number of tokens")).not.toBeInTheDocument());
      expect(mocked.setCoreTokens).toHaveBeenCalledWith(18000);
    });
  });
});
