import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { environment } from "../test/environment";
import { sessionPreview } from "../test/overview";
import { EnvironmentTotal } from "./EnvironmentTotal";

const mocked = vi.mocked(api, true);

const TOTAL = "≈ 18.4k tokens every session · 9.2% of context";
const PREVIEW = "≈ 18.4k → 12k tokens every session (−6.4k) in preview";

function renderTotal() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <EnvironmentTotal />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  mocked.previewSwitches.mockResolvedValue({ off: [], on: [] });
  mocked.getEnvironment.mockResolvedValue(environment());
});

describe("EnvironmentTotal", () => {
  it("shows the every-session estimate once the environment is read", async () => {
    renderTotal();

    expect(await screen.findByText(TOTAL)).toBeInTheDocument();
  });

  it("renders nothing before the environment is read", () => {
    mocked.getEnvironment.mockReturnValue(new Promise(() => {}));

    const { container } = renderTotal();

    expect(container).toBeEmptyDOMElement();
  });

  it("explains the window shares and the model in its tooltip", async () => {
    renderTotal();

    const total = await screen.findByText(TOTAL);

    expect(total).toHaveAttribute("title", expect.stringContaining("9% of a 200k window, 2% of a 1M window"));
    expect(total).toHaveAttribute("title", expect.stringContaining("Model: opus"));
  });

  it("marks a total above the warning threshold", async () => {
    mocked.getEnvironment.mockResolvedValue(environment({ totals: { ...environment().totals, warning: true } }));

    renderTotal();

    expect(await screen.findByText(TOTAL)).toHaveClass("status-bar__total--warning");
  });

  it("leaves a total under the threshold unmarked", async () => {
    renderTotal();

    expect(await screen.findByText(TOTAL)).not.toHaveClass("status-bar__total--warning");
  });

  describe("while the session preview leaves sources out", () => {
    const previewing = (patch = {}) =>
      mocked.sessionPreview.mockResolvedValue(
        sessionPreview({ change: "≈ 18.4k → 12k", delta: "−6.4k", windows: [{ window: 200000, label: "200k", share: 0.06, percent: "6%" }], ...patch }),
      );

    it.each([
      ["a source is left out", { off: ["user"], on: [] }],
      ["a turned-off plugin is turned on", { off: [], on: ["acme-tools"] }],
    ])("shows the change instead of the total while %s, with the preview's shares in the tooltip", async (_name, switches) => {
      previewing();
      mocked.previewSwitches.mockResolvedValue(switches);

      renderTotal();

      const total = await screen.findByText(PREVIEW);
      expect(total).toHaveAttribute("title", expect.stringContaining("6% of a 200k window"));
    });

    it("takes the warning tone from the preview", async () => {
      previewing({ warning: true });
      mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });

      renderTotal();

      expect(await screen.findByText(PREVIEW)).toHaveClass("status-bar__total--warning");
    });

    it("leaves the context share out of the change", async () => {
      previewing();
      mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });

      renderTotal();

      expect(await screen.findByText(PREVIEW)).not.toHaveTextContent("of context");
    });

    it("keeps the total when the preview reports no change", async () => {
      previewing({ change: null, delta: null });
      mocked.previewSwitches.mockResolvedValue({ off: ["user"], on: [] });

      renderTotal();

      expect(await screen.findByText(TOTAL)).toBeInTheDocument();
    });

    it("keeps the total and asks for no preview while nothing is switched", async () => {
      previewing();
      mocked.previewSwitches.mockResolvedValue({ off: [], on: [] });

      renderTotal();

      expect(await screen.findByText(TOTAL)).toBeInTheDocument();
      await vi.waitFor(() => expect(mocked.previewSwitches).toHaveBeenCalled());
      expect(mocked.sessionPreview).not.toHaveBeenCalled();
    });
  });

  it("leaves the model out of the tooltip when Claude Code's default applies", async () => {
    mocked.getEnvironment.mockResolvedValue(environment({ model: null }));

    renderTotal();

    const total = await screen.findByText(TOTAL);
    expect(total.getAttribute("title")).not.toContain("Model:");
  });
});
