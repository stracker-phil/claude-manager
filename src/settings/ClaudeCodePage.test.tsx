import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "@burrow/ui";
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

const picker = async () => within(await screen.findByRole("radiogroup", { name: "Terminal" }));
const coreField = async () => screen.findByRole("spinbutton", { name: "Claude Code core" });

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
  mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS);
  mocked.setTerminal.mockResolvedValue(undefined);
  mocked.setCoreTokens.mockResolvedValue(undefined);
});

describe("ClaudeCodePage", () => {
  it("shows no rows until the settings have arrived, then all four", async () => {
    let arrive: (value: typeof DEFAULT_SETTINGS) => void = () => {};
    mocked.getSettings.mockReturnValue(new Promise((resolve) => (arrive = resolve)));

    renderPage();

    await vi.waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());
    expect(screen.queryByRole("radiogroup", { name: "Terminal" })).not.toBeInTheDocument();
    expect(screen.queryByRole("spinbutton")).not.toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "Context window" })).not.toBeInTheDocument();

    arrive(DEFAULT_SETTINGS);

    expect(await screen.findByRole("radiogroup", { name: "Terminal" })).toBeInTheDocument();
    expect(screen.getAllByRole("spinbutton")).toHaveLength(2);
    expect(screen.getByRole("radiogroup", { name: "Context window" })).toBeInTheDocument();
  });

  describe("the terminal", () => {
    it("offers one segment per terminal app", async () => {
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("radio", { name: "Terminal" })).toBeInTheDocument();
      expect(segments.getAllByRole("radio").map((b) => b.textContent)).toEqual(["Terminal", "iTerm", "Ghostty", "Warp"]);
    });

    it("checks only the chosen terminal", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, terminal: "iterm" });
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("radio", { name: "iTerm", checked: true })).toBeInTheDocument();
      expect(segments.getAllByRole("radio", { checked: true })).toHaveLength(1);
    });

    it("turns off the terminals that are not installed and says so in their tooltip", async () => {
      renderPage();

      const segments = await picker();
      await segments.findByRole("radio", { name: "Terminal" });

      expect(segments.getByRole("radio", { name: "Terminal" })).toBeEnabled();
      for (const name of ["iTerm", "Ghostty", "Warp"]) {
        expect(segments.getByRole("radio", { name })).toBeDisabled();
        expect(segments.getByRole("radio", { name })).toHaveAttribute("title", `${name} isn't installed`);
      }
    });

    it("keeps the chosen terminal on even when it is no longer installed", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, terminal: "warp" });
      renderPage();

      const segments = await picker();

      expect(await segments.findByRole("radio", { name: "Warp", checked: true })).toBeEnabled();
    });

    it("saves the terminal that is clicked", async () => {
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();
      const segments = await picker();

      await userEvent.click(await segments.findByRole("radio", { name: "Ghostty" }));

      expect(mocked.setTerminal).toHaveBeenCalledWith("ghostty");
    });

    it("shows an error toast when saving fails", async () => {
      mocked.setTerminal.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      mocked.listTerminals.mockResolvedValue(DEFAULT_TERMINALS.map((t) => ({ ...t, installed: true })));
      renderPage();
      const segments = await picker();

      await userEvent.click(await segments.findByRole("radio", { name: "iTerm" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the terminal: Disk full");
    });
  });

  describe("the Claude Code core share", () => {
    it("shows the setting in tokens", async () => {
      renderPage();

      expect(await screen.findByDisplayValue("16000")).toBe(await coreField());
      expect(screen.getAllByText("tokens")).toHaveLength(2);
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

    it.each(["12.5", "-3"])("asks for a whole number instead of saving %j", async (text) => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), `${text}{Enter}`);

      expect(await screen.findByText("Enter a whole number of tokens")).toBeInTheDocument();
      expect(await coreField()).toBeInvalid();
      expect(mocked.setCoreTokens).not.toHaveBeenCalled();
    });

    it("brings the saved number back instead of saving an emptied field", async () => {
      renderPage();
      await screen.findByDisplayValue("16000");

      await userEvent.clear(await coreField());
      await userEvent.keyboard("{Enter}");

      expect(await coreField()).toHaveValue(16000);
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
      await userEvent.type(await coreField(), "12.5{Enter}");
      await screen.findByText("Enter a whole number of tokens");

      await userEvent.clear(await coreField());
      await userEvent.type(await coreField(), "18000{Enter}");

      await vi.waitFor(() => expect(screen.queryByText("Enter a whole number of tokens")).not.toBeInTheDocument());
      expect(mocked.setCoreTokens).toHaveBeenCalledWith(18000);
    });
  });

  describe("the warning threshold", () => {
    const warnField = () => screen.findByRole("spinbutton", { name: "Warn above" });

    it("shows the setting in tokens", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, warnAbove: 45000 });
      renderPage();

      expect(await screen.findByDisplayValue("45000")).toBe(await warnField());
    });

    it("saves a new number on Enter without touching the core share", async () => {
      renderPage();
      await screen.findByDisplayValue("30000");

      await userEvent.clear(await warnField());
      await userEvent.type(await warnField(), "50000{Enter}");

      expect(mocked.setWarnAbove).toHaveBeenCalledWith(50000);
      expect(mocked.setCoreTokens).not.toHaveBeenCalled();
    });

    it("asks for a whole number instead of saving a fraction", async () => {
      renderPage();
      await screen.findByDisplayValue("30000");

      await userEvent.clear(await warnField());
      await userEvent.type(await warnField(), "2.5{Enter}");

      expect(await screen.findByText("Enter a whole number of tokens")).toBeInTheDocument();
      expect(mocked.setWarnAbove).not.toHaveBeenCalled();
    });

    it("shows the limit Rust names for the field", async () => {
      mocked.setWarnAbove.mockRejectedValue({ kind: "invalid", message: "Invalid", field: { path: "warnAbove", message: "Between 1000 and 1000000 tokens" } });
      renderPage();
      await screen.findByDisplayValue("30000");

      await userEvent.clear(await warnField());
      await userEvent.type(await warnField(), "5{Enter}");

      expect(await screen.findByText("Between 1000 and 1000000 tokens")).toBeInTheDocument();
      expect(await warnField()).toBeInvalid();
    });
  });

  describe("the context window", () => {
    const windows = async () => within(await screen.findByRole("radiogroup", { name: "Context window" }));
    const choices = (selected: number) => DEFAULT_SETTINGS.contextWindows.map((choice) => ({ ...choice, selected: choice.window === selected }));

    it("offers one segment per window and checks only the selected one", async () => {
      mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, contextWindows: choices(1000000) });
      renderPage();

      const segments = await windows();

      expect(await segments.findByRole("radio", { name: "1M", checked: true })).toBeEnabled();
      expect(segments.getByRole("radio", { name: "200k", checked: false })).toBeEnabled();
      expect(segments.getAllByRole("radio", { checked: true })).toHaveLength(1);
    });

    it("hands the clicked window's size to Rust", async () => {
      renderPage();
      const segments = await windows();

      await userEvent.click(await segments.findByRole("radio", { name: "1M" }));

      expect(mocked.setContextWindow).toHaveBeenCalledWith(1000000);
    });

    it("keeps the selected window checked and sets it again when it is clicked", async () => {
      renderPage();
      const segments = await windows();

      await userEvent.click(await segments.findByRole("radio", { name: "200k", checked: true }));

      expect(mocked.setContextWindow).toHaveBeenCalledWith(200000);
      expect(segments.getByRole("radio", { name: "200k", checked: true })).toBeInTheDocument();
    });

    it("shows an error toast when setting the window fails", async () => {
      mocked.setContextWindow.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
      renderPage();
      const segments = await windows();

      await userEvent.click(await segments.findByRole("radio", { name: "1M" }));

      expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the context window: Disk full");
    });
  });
});
