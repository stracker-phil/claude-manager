import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { Toasts } from "@burrow/ui";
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
  it("offers Default, Automatic, Light and Dark in that order", async () => {
    renderPage();

    const tiles = within(await screen.findByRole("radiogroup", { name: "Mode" }));

    expect(tiles.getAllByRole("radio").map((b) => b.textContent)).toEqual(["Default", "Automatic", "Light", "Dark"]);
  });

  it.each([
    ["default", "Default"],
    ["system", "Automatic"],
    ["light", "Light"],
    ["dark", "Dark"],
  ] as const)("checks only the tile of the stored %s appearance, %s", async (appearance, label) => {
    mocked.getSettings.mockResolvedValue({ ...DEFAULT_SETTINGS, appearance });
    renderPage();

    const tiles = within(await screen.findByRole("radiogroup", { name: "Mode" }));

    expect(await tiles.findByRole("radio", { name: label, checked: true })).toBeInTheDocument();
    expect(tiles.getAllByRole("radio", { checked: true })).toHaveLength(1);
  });

  it.each([
    ["Default", ["default"]],
    ["Automatic", ["light", "dark"]],
    ["Light", ["light"]],
    ["Dark", ["dark"]],
  ])("draws the %s tile in the scheme(s) %j", async (label, schemes) => {
    renderPage();

    const tile = await screen.findByRole("radio", { name: label });

    expect([...tile.querySelectorAll("[data-scheme]")].map((el) => el.getAttribute("data-scheme"))).toEqual(schemes);
  });

  it("describes the mode and that the accent follows macOS", async () => {
    renderPage();

    expect(await screen.findByText("Mode")).toBeInTheDocument();
    expect(screen.getByText(/Default puts a dark sidebar and toolbar beside light content; Automatic follows macOS\. The accent color follows macOS\./)).toBeInTheDocument();
  });

  it.each([
    ["Default", "default"],
    ["Light", "light"],
    ["Dark", "dark"],
    ["Automatic", "system"],
  ])("saves %s as the appearance %s", async (label, appearance) => {
    renderPage();

    await userEvent.click(await screen.findByRole("radio", { name: label }));

    expect(mocked.setAppearance).toHaveBeenCalledWith(appearance);
  });

  it("shows an error toast when saving fails", async () => {
    mocked.setAppearance.mockRejectedValue({ kind: "io", message: "Disk full", code: null });
    renderPage();

    await userEvent.click(await screen.findByRole("radio", { name: "Light" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Could not change the appearance: Disk full");
  });
});
