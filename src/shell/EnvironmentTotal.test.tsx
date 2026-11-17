import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetPreview } from "../preview/state";
import { environment } from "../test/environment";
import { sessionPreview } from "../test/overview";
import { EnvironmentTotal } from "./EnvironmentTotal";

const mocked = vi.mocked(api, true);

function renderTotal() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <EnvironmentTotal />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetPreview();
  mocked.getEnvironment.mockResolvedValue(environment());
});

describe("EnvironmentTotal", () => {
  it("shows the every-session estimate once the environment is read", async () => {
    renderTotal();

    expect(await screen.findByText("≈ 18.4k tokens")).toBeInTheDocument();
  });

  it("renders nothing before the environment is read", () => {
    mocked.getEnvironment.mockReturnValue(new Promise(() => {}));

    const { container } = renderTotal();

    expect(container).toBeEmptyDOMElement();
  });

  it("explains the window shares and the model in its tooltip", async () => {
    renderTotal();

    const total = await screen.findByText("≈ 18.4k tokens");

    expect(total).toHaveAttribute("title", expect.stringContaining("9% of a 200k window, 2% of a 1M window"));
    expect(total).toHaveAttribute("title", expect.stringContaining("Model: opus"));
  });

  it("marks a total above the warning threshold", async () => {
    mocked.getEnvironment.mockResolvedValue(environment({ totals: { ...environment().totals, warning: true } }));

    renderTotal();

    expect(await screen.findByText("≈ 18.4k tokens")).toHaveClass("status-bar__total--warning");
  });

  it("leaves a total under the threshold unmarked", async () => {
    renderTotal();

    expect(await screen.findByText("≈ 18.4k tokens")).not.toHaveClass("status-bar__total--warning");
  });

  describe("while the session preview leaves sources out", () => {
    const previewing = (patch = {}) =>
      mocked.sessionPreview.mockResolvedValue(
        sessionPreview({ change: "≈ 18.4k → 12k", delta: "−6.4k", windows: [{ window: 200000, label: "200k", share: 0.06, percent: "6%" }], ...patch }),
      );

    it("shows the change instead of the total, with the preview's shares in the tooltip", async () => {
      previewing();
      resetPreview({ off: ["user"] });

      renderTotal();

      const total = await screen.findByText("≈ 18.4k → 12k tokens");
      expect(total).toHaveAttribute("title", expect.stringContaining("6% of a 200k window"));
      expect(total).toHaveAttribute("title", expect.stringContaining("−6.4k"));
      expect(mocked.sessionPreview).toHaveBeenCalledWith(["user"]);
    });

    it("takes the warning tone from the preview", async () => {
      previewing({ warning: true });
      resetPreview({ off: ["user"] });

      renderTotal();

      expect(await screen.findByText("≈ 18.4k → 12k tokens")).toHaveClass("status-bar__total--warning");
    });

    it("keeps the total when the preview reports no change", async () => {
      previewing({ change: null, delta: null });
      resetPreview({ off: ["user"] });

      renderTotal();

      expect(await screen.findByText("≈ 18.4k tokens")).toBeInTheDocument();
    });

    it("keeps the total and asks for no preview while every source is on", async () => {
      previewing();

      renderTotal();

      expect(await screen.findByText("≈ 18.4k tokens")).toBeInTheDocument();
      expect(mocked.sessionPreview).not.toHaveBeenCalled();
    });
  });

  it("leaves the model out of the tooltip when Claude Code's default applies", async () => {
    mocked.getEnvironment.mockResolvedValue(environment({ model: null }));

    renderTotal();

    const total = await screen.findByText("≈ 18.4k tokens");
    expect(total.getAttribute("title")).not.toContain("Model:");
  });
});
