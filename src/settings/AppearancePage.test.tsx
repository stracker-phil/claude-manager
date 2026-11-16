import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "../components/Toasts";
import { createQueryClient } from "../queries/queryClient";
import { resetStore } from "../state/store";
import { DEFAULT_SETTINGS } from "../test/apiMock";
import { AppearancePage } from "./AppearancePage";

const mocked = vi.mocked(api, true);

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <AppearancePage />
      <Toasts />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.getSettings.mockResolvedValue(DEFAULT_SETTINGS);
});

describe("AppearancePage", () => {
  it("offers Automatic, Light and Dark", async () => {
    renderPage();

    const tiles = within(await screen.findByRole("group", { name: "Mode" }));

    expect(tiles.getAllByRole("button").map((b) => b.textContent)).toEqual(["Automatic", "Light", "Dark"]);
  });

  it.each([
    ["system", "Automatic"],
    ["light", "Light"],
    ["dark", "Dark"],
  ] as const)("presses only the %s tile when the setting is %s", async (appearance, label) => {
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance });
    renderPage();

    const tiles = within(await screen.findByRole("group", { name: "Mode" }));

    expect(await tiles.findByRole("button", { name: label, pressed: true })).toBeInTheDocument();
    expect(tiles.getAllByRole("button", { pressed: true })).toHaveLength(1);
  });

  it("describes the mode and that the accent follows macOS", async () => {
    renderPage();

    expect(await screen.findByText("Mode")).toBeInTheDocument();
    expect(screen.getByText(/Automatic, which follows macOS\. The accent color follows macOS\./)).toBeInTheDocument();
  });

  it.each([
    ["Light", "light"],
    ["Dark", "dark"],
    ["Automatic", "system"],
  ])("saves %s as the appearance %s", async (label, appearance) => {
    renderPage();

    await userEvent.click(await screen.findByRole("button", { name: label }));

    expect(mocked.setAppearance).toHaveBeenCalledWith(appearance);
  });

  it("shows an error toast when saving fails", async () => {
    mocked.setAppearance.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    renderPage();

    await userEvent.click(await screen.findByRole("button", { name: "Light" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the appearance: Disk full");
  });
});
